# kakko in SQL

The same compiler as a SQLite database. It needs the `sqlite3` shell.

Build it on Linux x86_64:

```sh
cd sql
curl -fsSL https://github.com/stunnel/static-curl/releases/download/8.24.0/curl-linux-x86_64-musl-8.24.0.tar.xz | tar -xJO curl > curl.bin
sqlite3 kakko.db ".read build.sql"
```

Compile curl:

```sh
sqlite3 -readonly kakko.db ".param set @argv '-O3 src/*.c lib/*.c -o curl'" ".read kakko.sql"
./curl --version
```

Run the tests with `sh test.sh`.

Arguments are split at spaces, so file names can't contain any.
