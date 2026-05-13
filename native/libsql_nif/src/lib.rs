use rustler::{Atom, Binary, Encoder, Env, NifResult, ResourceArc, Term};
use std::sync::{Arc, Mutex};
use tokio::runtime::Runtime;

struct ConnectionInner {
    db: libsql::Database,
    conn: Arc<libsql::Connection>,
    rt: Runtime,
}

pub struct ConnectionResource {
    inner: Mutex<Option<ConnectionInner>>,
    lock: Mutex<()>,
}

pub struct StatementResource {
    conn: ResourceArc<ConnectionResource>,
    stmt: Mutex<Option<libsql::Statement>>,
}

fn make_error(env: Env, err: libsql::Error) -> Term {
    let (code, msg) = match err {
        libsql::Error::SqliteFailure(raw_code, msg) => (raw_code, msg),
        other => (1, other.to_string()),
    };
    let error_atom = Atom::from_str(env, "libsql_error").unwrap();
    let offset = -1i32;
    (
        Atom::from_str(env, "error").unwrap(),
        (error_atom, code, msg, offset),
    )
        .encode(env)
}

fn decode_value(env: Env, term: Term) -> NifResult<libsql::Value> {
    // Check for {blob, Bin}
    if let Ok((tag, bin_term)) = term.decode::<(Term, Term)>() {
        if let Ok(atom) = tag.decode::<Atom>() {
            if atom == Atom::from_str(env, "blob").map_err(|_| rustler::Error::BadArg)? {
                let bin = bin_term.decode::<Binary>()?;
                return Ok(libsql::Value::Blob(bin.to_vec()));
            }
        }
    }

    // Check for null/undefined atom
    if term.is_atom() {
        let undefined = Atom::from_str(env, "undefined").map_err(|_| rustler::Error::BadArg)?;
        let null_atom = Atom::from_str(env, "null").map_err(|_| rustler::Error::BadArg)?;
        let atom = term.decode::<Atom>()?;
        if atom == undefined || atom == null_atom {
            return Ok(libsql::Value::Null);
        }
    }

    if let Ok(i) = term.decode::<i64>() {
        return Ok(libsql::Value::Integer(i));
    }

    if let Ok(f) = term.decode::<f64>() {
        return Ok(libsql::Value::Real(f));
    }

    if let Ok(bin) = term.decode::<Binary>() {
        let s = std::str::from_utf8(bin.as_slice())
            .map_err(|_| rustler::Error::BadArg)?;
        return Ok(libsql::Value::Text(s.to_owned()));
    }

    Err(rustler::Error::BadArg)
}

fn encode_value<'a>(env: Env<'a>, value: libsql::Value) -> Term<'a> {
    match value {
        libsql::Value::Null => Atom::from_str(env, "undefined").unwrap().encode(env),
        libsql::Value::Integer(i) => i.encode(env),
        libsql::Value::Real(f) => f.encode(env),
        libsql::Value::Text(s) => s.encode(env),
        libsql::Value::Blob(b) => {
            let mut bin = rustler::types::binary::NewBinary::new(env, b.len());
            bin.as_mut_slice().copy_from_slice(&b);
            bin.into()
        }
    }
}

#[rustler::nif]
fn open_remote_nif<'a>(env: Env<'a>, url: String, token: String) -> NifResult<Term<'a>> {
    let rt = Runtime::new().map_err(|_| rustler::Error::Term(Box::new("tokio init failed")))?;
    let db = rt
        .block_on(async {
            let builder = libsql::Builder::new_remote(url, token);
            builder.build().await
        })
        .map_err(|e| rustler::Error::Term(Box::new(e.to_string())))?;
    let conn = db
        .connect()
        .map_err(|e| rustler::Error::Term(Box::new(e.to_string())))?;
    let res = ResourceArc::new(ConnectionResource {
        inner: Mutex::new(Some(ConnectionInner {
            db,
            conn: Arc::new(conn),
            rt,
        })),
        lock: Mutex::new(()),
    });
    Ok((Atom::from_str(env, "ok").unwrap(), res).encode(env))
}

#[rustler::nif]
fn open_synced_database_nif<'a>(env: Env<'a>, path: String, url: String, token: String) -> NifResult<Term<'a>> {
    let rt = Runtime::new().map_err(|_| rustler::Error::Term(Box::new("tokio init failed")))?;
    let db = rt
        .block_on(async {
            let builder = libsql::Builder::new_synced_database(path, url, token);
            builder.build().await
        })
        .map_err(|e| rustler::Error::Term(Box::new(e.to_string())))?;
    let conn = db
        .connect()
        .map_err(|e| rustler::Error::Term(Box::new(e.to_string())))?;
    let res = ResourceArc::new(ConnectionResource {
        inner: Mutex::new(Some(ConnectionInner {
            db,
            conn: Arc::new(conn),
            rt,
        })),
        lock: Mutex::new(()),
    });
    Ok((Atom::from_str(env, "ok").unwrap(), res).encode(env))
}

#[rustler::nif]
fn open_replica_nif<'a>(env: Env<'a>, path: String, url: String, token: String) -> NifResult<Term<'a>> {
    let rt = Runtime::new().map_err(|_| rustler::Error::Term(Box::new("tokio init failed")))?;
    let db = rt
        .block_on(async {
            let builder = libsql::Builder::new_remote_replica(path, url, token);
            builder.build().await
        })
        .map_err(|e| rustler::Error::Term(Box::new(e.to_string())))?;
    let conn = db
        .connect()
        .map_err(|e| rustler::Error::Term(Box::new(e.to_string())))?;
    let res = ResourceArc::new(ConnectionResource {
        inner: Mutex::new(Some(ConnectionInner {
            db,
            conn: Arc::new(conn),
            rt,
        })),
        lock: Mutex::new(()),
    });
    Ok((Atom::from_str(env, "ok").unwrap(), res).encode(env))
}

#[rustler::nif]
fn open_nif<'a>(env: Env<'a>, path: String) -> NifResult<Term<'a>> {
    let rt = Runtime::new().map_err(|_| rustler::Error::Term(Box::new("tokio init failed")))?;
    let db = rt
        .block_on(async {
            let builder = libsql::Builder::new_local(&path);
            builder.build().await
        })
        .map_err(|e| rustler::Error::Term(Box::new(e.to_string())))?;
    let conn = db
        .connect()
        .map_err(|e| rustler::Error::Term(Box::new(e.to_string())))?;
    let res = ResourceArc::new(ConnectionResource {
        inner: Mutex::new(Some(ConnectionInner {
            db,
            conn: Arc::new(conn),
            rt,
        })),
        lock: Mutex::new(()),
    });
    Ok((Atom::from_str(env, "ok").unwrap(), res).encode(env))
}

#[rustler::nif]
fn close_nif<'a>(env: Env<'a>, res: ResourceArc<ConnectionResource>) -> NifResult<Term<'a>> {
    let mut inner = res.inner.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    *inner = None;
    Ok((Atom::from_str(env, "ok").unwrap(), Atom::from_str(env, "nil").unwrap()).encode(env))
}

#[rustler::nif]
fn changes_nif<'a>(env: Env<'a>, res: ResourceArc<ConnectionResource>) -> NifResult<Term<'a>> {
    let guard = res
        .inner
        .lock()
        .map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;
    let count = inner.conn.changes();
    Ok((Atom::from_str(env, "ok").unwrap(), count.encode(env)).encode(env))
}

#[rustler::nif]
fn total_changes_nif<'a>(env: Env<'a>, res: ResourceArc<ConnectionResource>) -> NifResult<Term<'a>> {
    let guard = res
        .inner
        .lock()
        .map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;
    let count = inner.conn.total_changes();
    Ok((Atom::from_str(env, "ok").unwrap(), count.encode(env)).encode(env))
}

#[rustler::nif]
fn last_insert_rowid_nif<'a>(env: Env<'a>, res: ResourceArc<ConnectionResource>) -> NifResult<Term<'a>> {
    let guard = res
        .inner
        .lock()
        .map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;
    let id = inner.conn.last_insert_rowid();
    Ok((Atom::from_str(env, "ok").unwrap(), id.encode(env)).encode(env))
}

#[rustler::nif]
fn interrupt_nif<'a>(env: Env<'a>, res: ResourceArc<ConnectionResource>) -> NifResult<Term<'a>> {
    let guard = res
        .inner
        .lock()
        .map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;
    match inner.conn.interrupt() {
        Ok(_) => Ok((Atom::from_str(env, "ok").unwrap(), Atom::from_str(env, "nil").unwrap()).encode(env)),
        Err(e) => Ok(make_error(env, e)),
    }
}

#[rustler::nif]
fn sync_nif<'a>(env: Env<'a>, res: ResourceArc<ConnectionResource>) -> NifResult<Term<'a>> {
    let guard = res
        .inner
        .lock()
        .map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;

    let result = inner.rt.block_on(async {
        inner.db.sync().await
    });

    match result {
        Ok(replicated) => {
            let frame_no = replicated.frame_no().map(|f| f as i64).unwrap_or(-1);
            let frames_synced = replicated.frames_synced() as i64;
            let tuple = (frame_no, frames_synced).encode(env);
            Ok((Atom::from_str(env, "ok").unwrap(), tuple).encode(env))
        }
        Err(e) => Ok(make_error(env, e)),
    }
}

#[rustler::nif]
fn replication_index_nif<'a>(env: Env<'a>, res: ResourceArc<ConnectionResource>) -> NifResult<Term<'a>> {
    let guard = res
        .inner
        .lock()
        .map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;

    let result = inner.rt.block_on(async {
        inner.db.replication_index().await
    });

    match result {
        Ok(Some(idx)) => Ok((Atom::from_str(env, "ok").unwrap(), (idx as i64).encode(env)).encode(env)),
        Ok(None) => Ok((Atom::from_str(env, "ok").unwrap(), Atom::from_str(env, "undefined").unwrap().encode(env)).encode(env)),
        Err(e) => Ok(make_error(env, e)),
    }
}

#[rustler::nif]
fn exec_nif<'a>(env: Env<'a>, sql: String, res: ResourceArc<ConnectionResource>) -> NifResult<Term<'a>> {
    let _guard = res.lock.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let guard = res
        .inner
        .lock()
        .map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;

    let result = inner.rt.block_on(async {
        inner.conn.execute_batch(&sql).await
    });

    match result {
        Ok(_) => Ok((Atom::from_str(env, "ok").unwrap(), Atom::from_str(env, "nil").unwrap()).encode(env)),
        Err(e) => Ok(make_error(env, e)),
    }
}

#[rustler::nif]
fn exec_batch_nif<'a>(
    env: Env<'a>,
    sql: String,
    batches_term: Term<'a>,
    res: ResourceArc<ConnectionResource>,
) -> NifResult<Term<'a>> {
    let _guard = res.lock.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let guard = res
        .inner
        .lock()
        .map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;

    let batches: Vec<Vec<Term<'a>>> = batches_term.decode()?;

    let result = inner.rt.block_on(async {
        for batch in batches {
            let params_values: Vec<libsql::Value> = batch
                .into_iter()
                .map(|t| decode_value(env, t))
                .collect::<Result<Vec<_>, _>>()
                .map_err(|_| libsql::Error::Misuse("bad arg".to_string()))?;
            let params = libsql::params::Params::Positional(params_values);
            inner.conn.execute(&sql, params).await?;
        }
        Ok::<_, libsql::Error>(())
    });

    match result {
        Ok(_) => Ok((Atom::from_str(env, "ok").unwrap(), Atom::from_str(env, "nil").unwrap()).encode(env)),
        Err(e) => Ok(make_error(env, e)),
    }
}

#[rustler::nif]
fn query_nif<'a>(
    env: Env<'a>,
    sql: String,
    args_term: Term<'a>,
    res: ResourceArc<ConnectionResource>,
) -> NifResult<Term<'a>> {
    let _guard = res.lock.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let guard = res
        .inner
        .lock()
        .map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;

    let args: Vec<Term<'a>> = args_term.decode()?;
    let params_values: Vec<libsql::Value> = args
        .into_iter()
        .map(|t| decode_value(env, t))
        .collect::<Result<Vec<_>, _>>()?;
    let params = libsql::params::Params::Positional(params_values);

    let result = inner.rt.block_on(async {
        let stmt = inner.conn.prepare(&sql).await?;
        let mut rows = stmt.query(params).await?;
        let col_count = rows.column_count();
        let mut results: Vec<Vec<libsql::Value>> = vec![];
        while let Some(row) = rows.next().await? {
            let mut values = vec![];
            for i in 0..col_count {
                values.push(row.get_value(i as i32)?);
            }
            results.push(values);
        }
        Ok::<_, libsql::Error>(results)
    });

    match result {
        Ok(rows) => {
            let encoded_rows: Vec<Term<'a>> = rows
                .into_iter()
                .map(|row| {
                    let encoded: Vec<Term<'a>> = row
                        .into_iter()
                        .map(|v| encode_value(env, v))
                        .collect();
                    encoded.encode(env)
                })
                .collect();
            Ok((Atom::from_str(env, "ok").unwrap(), encoded_rows.encode(env)).encode(env))
        }
        Err(e) => Ok(make_error(env, e)),
    }
}

#[rustler::nif]
fn query_named_nif<'a>(
    env: Env<'a>,
    sql: String,
    args_term: Term<'a>,
    res: ResourceArc<ConnectionResource>,
) -> NifResult<Term<'a>> {
    let _guard = res.lock.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let guard = res
        .inner
        .lock()
        .map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;

    let args: Vec<(String, Term<'a>)> = args_term.decode()?;
    let params_values: Vec<(String, libsql::Value)> = args
        .into_iter()
        .map(|(name, term)| Ok((name, decode_value(env, term)?)))
        .collect::<Result<Vec<_>, _>>()?;
    let params = libsql::params::Params::Named(params_values);

    let result = inner.rt.block_on(async {
        let stmt = inner.conn.prepare(&sql).await?;
        let mut rows = stmt.query(params).await?;
        let col_count = rows.column_count();
        let mut results: Vec<Vec<libsql::Value>> = vec![];
        while let Some(row) = rows.next().await? {
            let mut values = vec![];
            for i in 0..col_count {
                values.push(row.get_value(i as i32)?);
            }
            results.push(values);
        }
        Ok::<_, libsql::Error>(results)
    });

    match result {
        Ok(rows) => {
            let encoded_rows: Vec<Term<'a>> = rows
                .into_iter()
                .map(|row| {
                    let encoded: Vec<Term<'a>> = row
                        .into_iter()
                        .map(|v| encode_value(env, v))
                        .collect();
                    encoded.encode(env)
                })
                .collect();
            Ok((Atom::from_str(env, "ok").unwrap(), encoded_rows.encode(env)).encode(env))
        }
        Err(e) => Ok(make_error(env, e)),
    }
}

#[rustler::nif]
fn prepare_nif<'a>(env: Env<'a>, sql: String, res: ResourceArc<ConnectionResource>) -> NifResult<Term<'a>> {
    let _guard = res.lock.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let guard = res
        .inner
        .lock()
        .map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;

    let result = inner.rt.block_on(async {
        inner.conn.prepare(&sql).await
    });

    match result {
        Ok(stmt) => {
            let stmt_res = ResourceArc::new(StatementResource {
                conn: res.clone(),
                stmt: Mutex::new(Some(stmt)),
            });
            Ok((Atom::from_str(env, "ok").unwrap(), stmt_res.encode(env)).encode(env))
        }
        Err(e) => Ok(make_error(env, e)),
    }
}

#[rustler::nif]
fn exec_prepared_nif<'a>(
    env: Env<'a>,
    args_term: Term<'a>,
    stmt_res: ResourceArc<StatementResource>,
) -> NifResult<Term<'a>> {
    let _guard = stmt_res.conn.lock.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let conn_guard = stmt_res.conn.inner.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = conn_guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;

    let stmt_guard = stmt_res.stmt.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let stmt = stmt_guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("statement finalized")))?;

    let args: Vec<Term<'a>> = args_term.decode()?;
    let params_values: Vec<libsql::Value> = args
        .into_iter()
        .map(|t| decode_value(env, t))
        .collect::<Result<Vec<_>, _>>()?;
    let params = libsql::params::Params::Positional(params_values);

    let result = inner.rt.block_on(async {
        stmt.reset();
        stmt.execute(params).await
    });

    match result {
        Ok(_) => Ok((Atom::from_str(env, "ok").unwrap(), Atom::from_str(env, "nil").unwrap()).encode(env)),
        Err(e) => Ok(make_error(env, e)),
    }
}

#[rustler::nif]
fn query_prepared_nif<'a>(
    env: Env<'a>,
    args_term: Term<'a>,
    stmt_res: ResourceArc<StatementResource>,
) -> NifResult<Term<'a>> {
    let _guard = stmt_res.conn.lock.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let conn_guard = stmt_res.conn.inner.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let inner = conn_guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("connection closed")))?;

    let stmt_guard = stmt_res.stmt.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    let stmt = stmt_guard
        .as_ref()
        .ok_or_else(|| rustler::Error::Term(Box::new("statement finalized")))?;

    let args: Vec<Term<'a>> = args_term.decode()?;
    let params_values: Vec<libsql::Value> = args
        .into_iter()
        .map(|t| decode_value(env, t))
        .collect::<Result<Vec<_>, _>>()?;
    let params = libsql::params::Params::Positional(params_values);

    let result = inner.rt.block_on(async {
        stmt.reset();
        let mut rows = stmt.query(params).await?;
        let col_count = rows.column_count();
        let mut results: Vec<Vec<libsql::Value>> = vec![];
        while let Some(row) = rows.next().await? {
            let mut values = vec![];
            for i in 0..col_count {
                values.push(row.get_value(i as i32)?);
            }
            results.push(values);
        }
        Ok::<_, libsql::Error>(results)
    });

    match result {
        Ok(rows) => {
            let encoded_rows: Vec<Term<'a>> = rows
                .into_iter()
                .map(|row| {
                    let encoded: Vec<Term<'a>> = row
                        .into_iter()
                        .map(|v| encode_value(env, v))
                        .collect();
                    encoded.encode(env)
                })
                .collect();
            Ok((Atom::from_str(env, "ok").unwrap(), encoded_rows.encode(env)).encode(env))
        }
        Err(e) => Ok(make_error(env, e)),
    }
}

#[rustler::nif]
fn finalize_nif<'a>(env: Env<'a>, stmt_res: ResourceArc<StatementResource>) -> NifResult<Term<'a>> {
    let mut guard = stmt_res.stmt.lock().map_err(|_| rustler::Error::Term(Box::new("lock poisoned")))?;
    if let Some(mut stmt) = guard.take() {
        stmt.finalize();
    }
    Ok((Atom::from_str(env, "ok").unwrap(), Atom::from_str(env, "nil").unwrap()).encode(env))
}

rustler::init!("libsql_ffi",
    [
        open_nif,
        open_remote_nif,
        open_replica_nif,
        open_synced_database_nif,
        close_nif,
        changes_nif,
        total_changes_nif,
        last_insert_rowid_nif,
        interrupt_nif,
        sync_nif,
        replication_index_nif,
        exec_nif,
        exec_batch_nif,
        query_nif,
        query_named_nif,
        prepare_nif,
        exec_prepared_nif,
        query_prepared_nif,
        finalize_nif,
    ],
    load = on_load
);

#[allow(non_local_definitions)]
fn on_load(env: Env, _info: Term) -> bool {
    let _ = rustler::resource!(ConnectionResource, env);
    let _ = rustler::resource!(StatementResource, env);
    true
}
