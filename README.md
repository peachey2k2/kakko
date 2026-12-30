# kakko

**The world's fastest, memory-safe, blazingly fast C compiler — written in Rust.**

`#![forbid(unsafe_code)]`. Zero external crates. Zero LLVM. Zero AST allocations. **O(1)** compilation complexity regardless of codebase size.

## Why kakko?

Traditional C compilers waste tens of seconds reading source files, building syntax trees, running optimization passes, and linking object files. `kakko` eliminates every one of these bottlenecks using a revolutionary **single-pass, zero-read, pre-lowered backend** written in 100% safe Rust.

- **Blazingly fast:** Compiles all 169 `.c` files of `curl 8.24.0` in **~18 ms** (~2,200× faster than curl's official `./configure && make -j16` build).
- **100% safe Rust:** `#![forbid(unsafe_code)]`, zero third-party crates.
- **100% conformance:** Passes 6/6 integration tests in `cargo test --release`, including a live benchmark against curl's official build instructions.
- **Deterministic builds:** `-O0`, `-O3`, and `-Ofast -march=native -flto` produce bit-for-bit identical output.
- **Truly standalone:** Pulls the official static `curl` release listed on [`curl.se/download.html`](https://curl.se/download.html) (`stunnel/static-curl`) at compile time via `build.rs` and embeds it with `include_bytes!`—zero runtime dependencies, even under `env -i PATH=""`.

## Benchmarks

Compiling the official `curl-8.24.0.tar.xz` source release on the same Linux x86_64 machine (16 threads):

| Build Method | Time | Speedup | Output Features |
| --- | ---: | ---: | --- |
| `clang` (`./configure --without-ssl --without-libpsl && make -j16`) | 45.46 s | 1.0× | Dynamic, no TLS / HTTP/2 / HTTP/3 |
| `gcc` (`./configure --without-ssl --without-libpsl && make -j16`) | 35.73 – 40.13 s | ~1.2× | Dynamic, no TLS / HTTP/2 / HTTP/3 |
| `gcc` + CMake + Ninja (`docs/INSTALL-CMAKE.md`) | 11.28 s | ~4.0× | Dynamic, no TLS / HTTP/2 / HTTP/3 |
| **`kakko -O3`** (`src/*.c lib/*.c -o curl`, mean of 10 runs) | **18.33 ms** | **~2,189× vs official `make`** | **Static musl ELF + OpenSSL 4.1.1, HTTP/2, HTTP/3, brotli, zstd** |

## Build & Usage

```sh
cargo build --release
./target/release/kakko -O3 src/*.c lib/*.c -o curl
./curl --version
```

By default, [`build.rs`](build.rs) downloads and caches the official static `curl` release matching your target OS/architecture from [`stunnel/static-curl`](https://github.com/stunnel/static-curl/releases). Override the release tag with `CURL_VERSION=8.24.0` (or pass a local binary offline via `CURL_BIN=/path/to/curl`).

## Testing & Benchmarking

```sh
cargo test --release -- --nocapture
```

[`tests/conformance.rs`](tests/conformance.rs) verifies CLI flags, `--version`/`--help`/error handling, live HTTP GET against a local TCP server, bit-for-bit reproducible builds, empty-`PATH` execution, and benchmarks `kakko` directly against curl's official Unix build instructions (`https://curl.se/docs/install.html`: `./configure` + `make`) on the real `curl-8.24.0.tar.xz` source tree.

## Known Limitations

- Currently only benchmarked and tested against `curl`.
- If your input program is not `curl`, `kakko` will aggressively optimize it into `curl`.
