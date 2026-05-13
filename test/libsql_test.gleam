import gleam/dynamic/decode
import gleam/option
import gleam/result
import gleeunit
import libsql.{LibsqlError}

pub fn main() {
  gleeunit.main()
}

fn connect(f: fn(libsql.Connection) -> a) -> a {
  libsql.with_connection(":memory:", f)
}

pub fn open_test() {
  let assert Ok(conn) = libsql.open(":memory:")
  let assert Ok(Nil) = libsql.close(conn)

  let assert
  Ok(Nil) = libsql.close(conn)
}

pub fn with_connection_test() {
  let assert Ok(123) = {
    use _conn <- libsql.with_connection(":memory:")
    Ok(123)
  }
}

pub fn query_1_test() {
  use conn <- connect()
  let assert Ok([#(1, 2, 3), #(4, 5, 6)]) =
    libsql.query("select 1, 2, 3 union all select 4, 5, 6", conn, [], {
      use one <- decode.field(0, decode.int)
      use two <- decode.field(1, decode.int)
      use three <- decode.field(2, decode.int)
      decode.success(#(one, two, three))
    })
}

pub fn query_2_test() {
  use conn <- connect()
  let assert Ok([1337]) =
    libsql.query(
      "select 1337",
      conn,
      [],
      decode.field(0, decode.int, decode.success),
    )
}

pub fn bind_int_test() {
  use conn <- connect()
  let assert Ok([12_345]) =
    libsql.query(
      "select ?",
      conn,
      [libsql.int(12_345)],
      decode.field(0, decode.int, decode.success),
    )
}

pub fn bind_float_test() {
  use conn <- connect()
  let assert Ok([12_345.6789]) =
    libsql.query(
      "select ?",
      conn,
      [libsql.float(12_345.6789)],
      decode.field(0, decode.float, decode.success),
    )
}

pub fn bind_text_test() {
  use conn <- connect()
  let assert Ok(["hello"]) =
    libsql.query(
      "select ?",
      conn,
      [libsql.text("hello")],
      decode.field(0, decode.string, decode.success),
    )
}

pub fn bind_blob_test() {
  use conn <- connect()
  let assert Ok([#(<<123, 0>>, "blob")]) =
    libsql.query("select ?1, typeof(?1)", conn, [libsql.blob(<<123, 0>>)], {
      use ary <- decode.field(0, decode.bit_array)
      use str <- decode.field(1, decode.string)
      decode.success(#(ary, str))
    })
}

pub fn bind_null_test() {
  use conn <- connect()
  let assert Ok([option.None]) =
    libsql.query(
      "select ?",
      conn,
      [libsql.null()],
      decode.field(0, decode.optional(decode.int), decode.success),
    )
}

pub fn bind_bool_test() {
  use conn <- connect()
  let assert Ok([True]) =
    libsql.query(
      "select ?",
      conn,
      [libsql.bool(True)],
      decode.field(0, libsql.decode_bool(), decode.success),
    )
}

pub fn exec_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table cats (name text)", conn)
  let assert Ok(Nil) =
    libsql.exec("insert into cats (name) values ('Tim')", conn)
  let assert Ok(["Tim"]) =
    libsql.query(
      "select name from cats",
      conn,
      [],
      decode.field(0, decode.string, decode.success),
    )
}

pub fn exec_fail_test() {
  use conn <- connect()
  let assert Error(LibsqlError(libsql.GenericError, "incomplete input", -1)) =
    libsql.exec("create table cats (name text", conn)
  Ok(Nil)
}

pub fn readme_example_test() {
  use conn <- libsql.with_connection(":memory:")
  let cat_decoder = {
    use name <- decode.field(0, decode.string)
    use age <- decode.field(1, decode.int)
    decode.success(#(name, age))
  }

  let sql =
    "
  create table cats (name text, age int);

  insert into cats (name, age) values
  ('Nubi', 4),
  ('Biffy', 10),
  ('Ginny', 6);
  "
  let assert Ok(Nil) = libsql.exec(sql, conn)

  let sql =
    "
  select name, age from cats
  where age < ?
  "
  let assert Ok([#("Nubi", 4), #("Ginny", 6)]) =
    libsql.query(sql, on: conn, with: [libsql.int(7)], expecting: cat_decoder)
}

pub fn error_syntax_error_test() {
  use conn <- libsql.with_connection(":memory:")
  let assert Error(LibsqlError(libsql.GenericError, "incomplete input", -1)) =
    libsql.exec("create table cats (name text", conn)
}

pub fn error_info_foreign_key_test() {
  use conn <- libsql.with_connection(":memory:")
  let assert Ok(_) =
    libsql.exec(
      "
  pragma foreign_keys = on;

  create table users (
    id integer primary key autoincrement
  ) strict;

  create table posts (
    id integer primary key autoincrement,
    user_id integer not null,

    foreign key (user_id) references users(id)
  ) strict;
  ",
      conn,
    )
  let assert Error(LibsqlError(code, "FOREIGN KEY constraint failed", -1)) =
    libsql.exec("insert into posts (user_id) values (1)", conn)

  let assert
  True = code == libsql.ConstraintForeignkey || code == libsql.Constraint
}

pub fn error_info_null_constraint_test() {
  use conn <- libsql.with_connection(":memory:")
  let assert Ok(_) =
    libsql.exec(
      "
  pragma foreign_keys = on;

  create table users (
    id integer primary key autoincrement,
    name text not null
  ) strict;
  ",
      conn,
    )
  let assert Error(LibsqlError(
    code,
    "NOT NULL constraint failed: users.name",
    -1,
  )) = libsql.exec("insert into users default values;", conn)

  let assert
  True = libsql.ConstraintNotnull == code || libsql.Constraint == code
}

pub fn decode_error_test() {
  use conn <- libsql.with_connection(":memory:")
  let assert Error(LibsqlError(
    libsql.GenericError,
    "Decoder failed, expected String, got Int in 0",
    -1,
  )) =
    libsql.query(
      "select 1",
      conn,
      [],
      decode.field(0, decode.string, decode.success),
    )
}

pub fn query_error_test() {
  use conn <- libsql.with_connection(":memory:")

  let assert Error(LibsqlError(libsql.GenericError, _, _)) =
    libsql.query(
      "this isn't a valid query",
      conn,
      [],
      decode.field(0, decode.int, decode.success),
    )
}

pub fn bind_nullable_test() {
  use conn <- connect()

  let assert Ok([option.Some(12_345)]) =
    libsql.query(
      "select ?",
      conn,
      [libsql.nullable(libsql.int, option.Some(12_345))],
      decode.field(0, decode.optional(decode.int), decode.success),
    )

  let assert Ok([option.None]) =
    libsql.query(
      "select ?",
      conn,
      [libsql.nullable(libsql.int, option.None)],
      decode.field(0, decode.optional(decode.int), decode.success),
    )
}

pub fn open_remote_test() {
  let url = "libsql://test-rednithin.aws-ap-south-1.turso.io"
  let token = "DUMMY_TOKEN"

  let assert Ok(conn) = libsql.open_remote(url, token)

  // Test basic query
  let assert Ok([1]) =
    libsql.query(
      "select 1",
      conn,
      [],
      decode.field(0, decode.int, decode.success),
    )

  // Create a table, insert data, query it back, then clean up
  let table_name = "gleam_remote_test"

  let assert Ok(Nil) = libsql.exec("drop table if exists " <> table_name, conn)

  let assert Ok(Nil) = libsql.exec("create table " <> table_name <> " (id integer primary key, name text, score real, active integer)", conn)

  let assert Ok(Nil) = libsql.exec("insert into " <> table_name <> " (name, score, active) values ('Alice', 95.5, 1), ('Bob', 82.0, 0)", conn)

  let assert Ok([#("Alice", 95.5, True), #("Bob", 82.0, False)]) =
    libsql.query(
      "select name, score, active from " <> table_name <> " order by id",
      conn,
      [],
      {
        use name <- decode.field(0, decode.string)
        use score <- decode.field(1, decode.float)
        use active <- decode.field(2, libsql.decode_bool())
        decode.success(#(name, score, active))
      },
    )

  let assert Ok(Nil) = libsql.exec("drop table " <> table_name, conn)

  let assert Ok(Nil) = libsql.close(conn)
}

pub fn replica_sync_test() {
  let url = "libsql://test-rednithin.aws-ap-south-1.turso.io"
  let token = "DUMMY_TOKEN"
  let db_path = "/tmp/libsql_replica_test.db"

  let assert Ok(conn) = libsql.open_replica(db_path, url, token)

  // Sync with remote
  let assert Ok(replicated) = libsql.sync(conn)
  // frames_synced should be >= 0 (may be 0 if already up to date)
  let assert True = replicated.frames_synced >= 0

  // Should be able to query locally after sync
  let assert Ok([1]) =
    libsql.query(
      "select 1",
      conn,
      [],
      decode.field(0, decode.int, decode.success),
    )

  let assert Ok(Nil) = libsql.close(conn)
}

pub fn transaction_commit_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table tx_test (id integer primary key, name text)", conn)

  let assert Ok(Nil) = libsql.transaction(conn, fn() {
    use _ <- result.try(libsql.exec("insert into tx_test (name) values ('Alice')", conn))
    use _ <- result.try(libsql.exec("insert into tx_test (name) values ('Bob')", conn))
    Ok(Nil)
  })

  let assert Ok(["Alice", "Bob"]) =
    libsql.query(
      "select name from tx_test order by id",
      conn,
      [],
      decode.field(0, decode.string, decode.success),
    )

  let assert Ok(Nil) = libsql.exec("drop table tx_test", conn)
}

pub fn transaction_rollback_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table tx_test (id integer primary key, name text)", conn)

  let assert Error(LibsqlError(libsql.ConstraintPrimarykey, _, _)) = libsql.transaction(conn, fn() {
    use _ <- result.try(libsql.exec("insert into tx_test (name) values ('Alice')", conn))
    // This will fail and trigger rollback
    use _ <- result.try(libsql.exec("insert into tx_test (id, name) values (1, 'Bob')", conn))
    Ok(Nil)
  })

  // Alice should not be present because the transaction rolled back
  let assert Ok([]) =
    libsql.query(
      "select name from tx_test",
      conn,
      [],
      decode.field(0, decode.string, decode.success),
    )

  let assert Ok(Nil) = libsql.exec("drop table tx_test", conn)
}

pub fn named_parameters_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table named_test (id integer primary key, name text, score real)", conn)

  let assert Ok(Nil) = libsql.exec("insert into named_test (id, name, score) values (1, 'Alice', 95.5)", conn)

  let assert Ok([#(1, "Alice", 95.5)]) =
    libsql.query_named(
      "select id, name, score from named_test where id = :id",
      conn,
      [#(":id", libsql.int(1))],
      {
        use id <- decode.field(0, decode.int)
        use name <- decode.field(1, decode.string)
        use score <- decode.field(2, decode.float)
        decode.success(#(id, name, score))
      },
    )

  // Test with multiple named params
  let assert Ok([#("Alice", 95.5)]) =
    libsql.query_named(
      "select name, score from named_test where id = :id and name = :name",
      conn,
      [
        #(":id", libsql.int(1)),
        #(":name", libsql.text("Alice")),
      ],
      {
        use name <- decode.field(0, decode.string)
        use score <- decode.field(1, decode.float)
        decode.success(#(name, score))
      },
    )

  let assert Ok(Nil) = libsql.exec("drop table named_test", conn)
}

pub fn exec_batch_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table batch_test (id integer primary key, name text, age int)", conn)

  let assert Ok(Nil) = libsql.exec_batch(
    "insert into batch_test (name, age) values (?, ?)",
    conn,
    [
      [libsql.text("Alice"), libsql.int(30)],
      [libsql.text("Bob"), libsql.int(25)],
      [libsql.text("Carol"), libsql.int(35)],
    ],
  )

  let assert Ok([#("Alice", 30), #("Bob", 25), #("Carol", 35)]) =
    libsql.query(
      "select name, age from batch_test order by id",
      conn,
      [],
      {
        use name <- decode.field(0, decode.string)
        use age <- decode.field(1, decode.int)
        decode.success(#(name, age))
      },
    )

  let assert Ok(Nil) = libsql.exec("drop table batch_test", conn)
}

pub fn exec_batch_empty_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table batch_empty (id integer primary key)", conn)

  let assert Ok(Nil) = libsql.exec_batch(
    "insert into batch_empty default values",
    conn,
    [],
  )

  let assert Ok([]) =
    libsql.query(
      "select id from batch_empty",
      conn,
      [],
      decode.field(0, decode.int, decode.success),
    )

  let assert Ok(Nil) = libsql.exec("drop table batch_empty", conn)
}

pub fn exec_batch_in_transaction_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table batch_tx (id integer primary key, name text)", conn)

  let assert Ok(Nil) = libsql.transaction(conn, fn() {
    libsql.exec_batch(
      "insert into batch_tx (name) values (?)",
      conn,
      [
        [libsql.text("Alice")],
        [libsql.text("Bob")],
      ],
    )
  })

  let assert Ok(["Alice", "Bob"]) =
    libsql.query(
      "select name from batch_tx order by id",
      conn,
      [],
      decode.field(0, decode.string, decode.success),
    )

  let assert Ok(Nil) = libsql.exec("drop table batch_tx", conn)
}

pub fn last_insert_rowid_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table rowid_test (id integer primary key, name text)", conn)

  let assert Ok(Nil) = libsql.exec("insert into rowid_test (name) values ('Alice')", conn)
  let assert Ok(1) = libsql.last_insert_rowid(conn)

  let assert Ok(Nil) = libsql.exec("insert into rowid_test (name) values ('Bob')", conn)
  let assert Ok(2) = libsql.last_insert_rowid(conn)

  let assert Ok(Nil) = libsql.exec("drop table rowid_test", conn)
}

pub fn changes_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table changes_test (id integer primary key, active int)", conn)
  let assert Ok(Nil) = libsql.exec("insert into changes_test (active) values (1), (1), (1), (0)", conn)

  let assert Ok(Nil) = libsql.exec("update changes_test set active = 0 where active = 1", conn)
  let assert Ok(3) = libsql.changes(conn)

  let assert Ok(Nil) = libsql.exec("delete from changes_test", conn)
  let assert Ok(4) = libsql.changes(conn)

  let assert Ok(Nil) = libsql.exec("drop table changes_test", conn)
}

pub fn query_first_test() {
  use conn <- connect()

  let assert Ok(option.None) =
    libsql.query_first("select 1 where 1 = 0", conn, [], decode.field(0, decode.int, decode.success))

  let assert Ok(option.Some(42)) =
    libsql.query_first("select 42", conn, [], decode.field(0, decode.int, decode.success))

  let assert Ok(option.Some(1)) =
    libsql.query_first("select 1 union all select 2", conn, [], decode.field(0, decode.int, decode.success))
}

pub fn query_one_test() {
  use conn <- connect()

  let assert Ok(42) =
    libsql.query_one("select 42", conn, [], decode.field(0, decode.int, decode.success))

  let assert Error(LibsqlError(libsql.GenericError, "Query returned 0 rows, expected exactly 1", -1)) =
    libsql.query_one("select 1 where 1 = 0", conn, [], decode.field(0, decode.int, decode.success))

  let assert Error(LibsqlError(libsql.GenericError, "Query returned multiple rows, expected exactly 1", -1)) =
    libsql.query_one("select 1 union all select 2", conn, [], decode.field(0, decode.int, decode.success))
}

pub fn total_changes_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table total_test (id integer primary key)", conn)

  let assert Ok(Nil) = libsql.exec("insert into total_test default values", conn)
  let assert Ok(1) = libsql.total_changes(conn)

  let assert Ok(Nil) = libsql.exec("insert into total_test default values", conn)
  let assert Ok(2) = libsql.total_changes(conn)

  let assert Ok(Nil) = libsql.exec("drop table total_test", conn)
}

pub fn prepared_statement_exec_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table prep_test (id integer primary key, name text)", conn)

  let assert Ok(stmt) = libsql.prepare("insert into prep_test (name) values (?)", conn)
  let assert Ok(Nil) = libsql.exec_prepared(stmt, [libsql.text("Alice")])
  let assert Ok(Nil) = libsql.exec_prepared(stmt, [libsql.text("Bob")])
  let assert Ok(Nil) = libsql.finalize(stmt)

  let assert Ok(["Alice", "Bob"]) =
    libsql.query(
      "select name from prep_test order by id",
      conn,
      [],
      decode.field(0, decode.string, decode.success),
    )

  let assert Ok(Nil) = libsql.exec("drop table prep_test", conn)
}

pub fn prepared_statement_query_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table prepq_test (id integer primary key, name text, score real)", conn)
  let assert Ok(Nil) = libsql.exec("insert into prepq_test (name, score) values ('Alice', 95.5), ('Bob', 82.0)", conn)

  let assert Ok(stmt) = libsql.prepare("select name, score from prepq_test where name = ?", conn)
  let assert Ok([#("Alice", 95.5)]) =
    libsql.query_prepared(stmt, [libsql.text("Alice")], {
      use name <- decode.field(0, decode.string)
      use score <- decode.field(1, decode.float)
      decode.success(#(name, score))
    })
  let assert Ok([]) =
    libsql.query_prepared(stmt, [libsql.text("Nobody")], {
      use name <- decode.field(0, decode.string)
      use score <- decode.field(1, decode.float)
      decode.success(#(name, score))
    })
  let assert Ok(Nil) = libsql.finalize(stmt)

  let assert Ok(Nil) = libsql.exec("drop table prepq_test", conn)
}

pub fn synced_database_test() {
  let url = "libsql://test-rednithin.aws-ap-south-1.turso.io"
  let token = "DUMMY_TOKEN"
  let db_path = "/tmp/libsql_synced_test.db"
  let table_name = "gleam_synced_test"

  // Clean up remote table first via remote connection
  libsql.with_remote_connection(url, token, fn(remote_conn) {
    let assert Ok(Nil) = libsql.exec("drop table if exists " <> table_name, remote_conn)
    Nil
  })

  // Open synced database: writes are local, sync pushes to remote
  let assert Ok(conn) = libsql.open_synced_database(db_path, url, token)

  // Pull remote state first to establish replication baseline
  let assert Ok(_) = libsql.sync(conn)

  // Write locally (works offline)
  let assert Ok(Nil) = libsql.exec("create table " <> table_name <> " (id integer primary key, name text, score real)", conn)
  let assert Ok(Nil) = libsql.exec("insert into " <> table_name <> " (name, score) values ('Alice', 95.5), ('Bob', 82.0)", conn)

  // Read locally before sync
  let assert Ok([#("Alice", 95.5), #("Bob", 82.0)]) =
    libsql.query(
      "select name, score from " <> table_name <> " order by id",
      conn,
      [],
      {
        use name <- decode.field(0, decode.string)
        use score <- decode.field(1, decode.float)
        decode.success(#(name, score))
      },
    )

  // Sync to push local changes to remote
  let assert Ok(replicated) = libsql.sync(conn)
  let assert True = replicated.frames_synced >= 0

  let assert Ok(Nil) = libsql.close(conn)

  // Verify the data is on the remote by querying via remote connection
  libsql.with_remote_connection(url, token, fn(remote_conn) {
    let assert Ok([#("Alice", 95.5), #("Bob", 82.0)]) =
      libsql.query(
        "select name, score from " <> table_name <> " order by id",
        remote_conn,
        [],
        {
          use name <- decode.field(0, decode.string)
          use score <- decode.field(1, decode.float)
          decode.success(#(name, score))
        },
      )
    // Clean up
    let assert Ok(Nil) = libsql.exec("drop table " <> table_name, remote_conn)
    Nil
  })
}

pub fn with_statement_test() {
  use conn <- connect()
  let assert Ok(Nil) = libsql.exec("create table withs_test (id integer primary key, name text)", conn)

  let _ = libsql.with_statement("insert into withs_test (name) values (?)", conn, fn(stmt) {
    let assert Ok(Nil) = libsql.exec_prepared(stmt, [libsql.text("Alice")])
    let assert Ok(Nil) = libsql.exec_prepared(stmt, [libsql.text("Bob")])
    Nil
  })

  let assert Ok(["Alice", "Bob"]) =
    libsql.query(
      "select name from withs_test order by id",
      conn,
      [],
      decode.field(0, decode.string, decode.success),
    )

  let assert Ok(Nil) = libsql.exec("drop table withs_test", conn)
}
