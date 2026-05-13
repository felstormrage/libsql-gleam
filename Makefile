.PHONY: all build test clean

UNAME_S := $(shell uname -s)
TARGET_DIR = native/libsql_nif/target/release

ifeq ($(UNAME_S),Linux)
	LIB = $(TARGET_DIR)/liblibsql_nif.so
	DEST = priv/libsql_nif.so
endif
ifeq ($(UNAME_S),Darwin)
	LIB = $(TARGET_DIR)/liblibsql_nif.dylib
	DEST = priv/libsql_nif.dylib
endif

all: build

build: $(DEST)

$(DEST): native/libsql_nif/src/lib.rs native/libsql_nif/Cargo.toml
	@mkdir -p priv
	cargo build --release --manifest-path native/libsql_nif/Cargo.toml
	cp $(LIB) $(DEST)

test: build
	gleam test

clean:
	rm -f priv/libsql_nif.*
	cargo clean --manifest-path native/libsql_nif/Cargo.toml
	gleam clean
