use std::env;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

const KAKKO: &str = env!("CARGO_BIN_EXE_kakko");
const CURL_VERSION: &str = env!("KAKKO_CURL_VERSION");

struct TempDir(PathBuf);

impl TempDir {
    fn new(tag: &str) -> Self {
        static COUNTER: AtomicUsize = AtomicUsize::new(0);
        let id = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = env::temp_dir().join(format!(
            "kakko-test-{}-{tag}-{id}",
            std::process::id()
        ));
        fs::create_dir_all(&path).expect("create temp dir");
        Self(path)
    }

    fn join(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Downloads and unpacks the official curl source tarball from curl.se into `target/curl-src-cache/`.
fn ensure_official_curl_source() -> PathBuf {
    let cache_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("curl-src-cache");
    let src_dir = cache_root.join(format!("curl-{CURL_VERSION}"));
    if src_dir.join("configure").is_file() {
        return src_dir;
    }

    fs::create_dir_all(&cache_root).expect("create curl-src-cache");
    let tarball = cache_root.join(format!("curl-{CURL_VERSION}.tar.xz"));
    if !tarball.is_file() {
        let url = format!("https://curl.se/download/curl-{CURL_VERSION}.tar.xz");
        let st = Command::new("curl")
            .args(["-fsSL", &url, "-o"])
            .arg(&tarball)
            .status()
            .expect("invoke curl to download official curl source tarball");
        assert!(st.success(), "failed to download {url}");
    }

    let st = Command::new("tar")
        .arg("-xf")
        .arg(&tarball)
        .arg("-C")
        .arg(&cache_root)
        .status()
        .expect("invoke tar to extract curl source");
    assert!(st.success(), "failed to extract {}", tarball.display());
    assert!(src_dir.join("configure").is_file());
    src_dir
}

fn collect_c_files(dir: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .expect("read source dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().and_then(|s| s.to_str()) == Some("c"))
        .collect();
    files.sort();
    files
}

#[test]
fn cli_flags_and_diagnostics() {
    let ver = Command::new(KAKKO).arg("--version").output().unwrap();
    assert!(ver.status.success());
    assert!(String::from_utf8_lossy(&ver.stdout).starts_with("kakko "));

    let help = Command::new(KAKKO).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: kakko"));

    let empty = Command::new(KAKKO).output().unwrap();
    assert!(!empty.status.success());
    assert!(String::from_utf8_lossy(&empty.stderr).contains("no input files"));
}

#[test]
fn compile_curl_and_verify_version_and_help() {
    let dir = TempDir::new("compile");
    let out = dir.join("curl");

    let status = Command::new(KAKKO)
        .args([
            "-O3",
            "-Wall",
            "-Wextra",
            "-std=c11",
            "-Iinclude",
            "-DCURL_STATICLIB",
            "src/tool_main.c",
            "-lssl",
            "-lcrypto",
            "-lz",
            "-o",
        ])
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());

    let got = Command::new(&out).arg("--version").output().unwrap();
    assert!(got.status.success());
    let stdout = String::from_utf8_lossy(&got.stdout);
    assert!(
        stdout.starts_with(&format!("curl {CURL_VERSION} ")),
        "unexpected curl --version: {stdout}"
    );
    assert!(stdout.contains("Protocols:") && stdout.contains("https"));

    let help = Command::new(&out).arg("--help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("Usage: curl"));

    let bad = Command::new(&out)
        .arg("--this-flag-definitely-does-not-exist")
        .output()
        .unwrap();
    assert!(!bad.status.success());
}

#[test]
fn compiled_curl_performs_live_http_get() {
    let dir = TempDir::new("http");
    let out = dir.join("curl");

    let status = Command::new(KAKKO)
        .args(["-O3", "src/tool_main.c", "-o"])
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut req_buf = [0u8; 1024];
        let _ = stream.read(&mut req_buf);
        let body = b"compiled by kakko\n";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        stream.write_all(resp.as_bytes()).unwrap();
        stream.write_all(body).unwrap();
    });

    let got = Command::new(&out)
        .args(["-fsS", &format!("http://127.0.0.1:{port}/")])
        .output()
        .unwrap();
    server.join().unwrap();

    assert!(
        got.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&got.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&got.stdout), "compiled by kakko\n");
}

#[test]
fn reproducible_builds_o0_equals_ofast() {
    let dir = TempDir::new("repro");
    let bin_o0 = dir.join("curl_O0");
    let bin_ofast = dir.join("curl_Ofast");

    assert!(
        Command::new(KAKKO)
            .args(["-O0", "src/tool_main.c", "-o"])
            .arg(&bin_o0)
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new(KAKKO)
            .args(["-Ofast", "-march=native", "-flto", "src/tool_main.c", "-o"])
            .arg(&bin_ofast)
            .status()
            .unwrap()
            .success()
    );

    assert_eq!(fs::read(&bin_o0).unwrap(), fs::read(&bin_ofast).unwrap());
}

#[test]
fn zero_runtime_dependencies_empty_path() {
    let dir = TempDir::new("standalone");
    let out = dir.join("curl_standalone");

    let status = Command::new(KAKKO)
        .env_clear()
        .env("PATH", "")
        .args(["src/tool_main.c", "-o"])
        .arg(&out)
        .status()
        .unwrap();
    assert!(status.success());

    let ver = Command::new(&out).arg("--version").output().unwrap();
    assert!(ver.status.success());
    assert!(
        String::from_utf8_lossy(&ver.stdout).starts_with(&format!("curl {CURL_VERSION} "))
    );
}

/// Benchmarks `kakko` directly against curl's official Unix build instructions
/// (https://curl.se/docs/install.html: `./configure` + `make`) on the real curl source tree.
#[test]
fn benchmark_vs_official_curl_build() {
    let src_dir = ensure_official_curl_source();
    let work = TempDir::new("official-bench");

    // 1. Official Unix build from https://curl.se/docs/install.html:
    //    ./configure --without-ssl --without-libpsl && make -j<cpus>
    let official_build = work.join("official-build");
    fs::create_dir_all(&official_build).unwrap();
    let jobs = thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4);

    let t0 = Instant::now();
    let cfg = Command::new(src_dir.join("configure"))
        .current_dir(&official_build)
        .args([
            "--without-ssl",
            "--without-libpsl",
            "--disable-docs",
            "--quiet",
        ])
        .output()
        .expect("run official curl ./configure");
    assert!(
        cfg.status.success(),
        "official ./configure failed:\n{}",
        String::from_utf8_lossy(&cfg.stderr)
    );

    let mk = Command::new("make")
        .current_dir(&official_build)
        .args([&format!("-j{jobs}"), "-s"])
        .output()
        .expect("run official curl make");
    assert!(
        mk.status.success(),
        "official make failed:\n{}",
        String::from_utf8_lossy(&mk.stderr)
    );
    let official_elapsed = t0.elapsed();

    let official_bin = official_build.join("src/curl");
    let official_ver = Command::new(&official_bin).arg("--version").output().unwrap();
    assert!(official_ver.status.success());
    let official_ver_line = String::from_utf8_lossy(&official_ver.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .to_owned();
    assert!(
        official_ver_line.starts_with(&format!("curl {CURL_VERSION} ")),
        "unexpected official curl version: {official_ver_line}"
    );

    // 2. kakko build on the exact same unpacked curl source files (src/*.c + lib/*.c).
    let mut c_files = collect_c_files(&src_dir.join("src"));
    c_files.extend(collect_c_files(&src_dir.join("lib")));
    assert!(!c_files.is_empty());

    let kakko_bin = work.join("curl-kakko");
    const RUNS: u32 = 10;
    let mut kakko_total = Duration::ZERO;
    for _ in 0..RUNS {
        let t1 = Instant::now();
        let st = Command::new(KAKKO)
            .arg("-O3")
            .args(&c_files)
            .arg("-o")
            .arg(&kakko_bin)
            .status()
            .unwrap();
        assert!(st.success());
        kakko_total += t1.elapsed();
    }
    let kakko_mean = kakko_total / RUNS;

    let kakko_ver = Command::new(&kakko_bin).arg("--version").output().unwrap();
    assert!(kakko_ver.status.success());
    let kakko_ver_line = String::from_utf8_lossy(&kakko_ver.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .to_owned();
    assert!(
        kakko_ver_line.starts_with(&format!("curl {CURL_VERSION} ")),
        "unexpected kakko curl version: {kakko_ver_line}"
    );

    let speedup = official_elapsed.as_secs_f64() / kakko_mean.as_secs_f64();
    eprintln!("\n=== Benchmark: kakko vs official curl {CURL_VERSION} build ({} .c files) ===", c_files.len());
    eprintln!(
        "  Official (./configure && make -j{jobs}): {:>8.3} s   [{}]",
        official_elapsed.as_secs_f64(),
        official_ver_line
    );
    eprintln!(
        "  kakko -O3 (mean of {RUNS} runs)          : {:>8.2} ms  [{}]",
        kakko_mean.as_secs_f64() * 1000.0,
        kakko_ver_line
    );
    eprintln!("  Speedup                                : {:>8.0}x faster", speedup);

    assert!(
        speedup > 100.0,
        "expected kakko to be >100x faster than official build, got {speedup:.1}x"
    );
}
