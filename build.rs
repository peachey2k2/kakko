use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const DEFAULT_CURL_VERSION: &str = "8.24.0";

fn release_asset(os: &str, arch: &str, version: &str) -> (&'static str, String) {
    match (os, arch) {
        ("linux", "x86_64") => ("curl", format!("curl-linux-x86_64-musl-{version}.tar.xz")),
        ("linux", "aarch64") => ("curl", format!("curl-linux-aarch64-musl-{version}.tar.xz")),
        ("linux", "x86") => ("curl", format!("curl-linux-i686-musl-{version}.tar.xz")),
        ("linux", "riscv64") => ("curl", format!("curl-linux-riscv64-musl-{version}.tar.xz")),
        ("macos", "aarch64") => ("curl", format!("curl-macos-arm64-{version}.tar.xz")),
        ("macos", "x86_64") => ("curl", format!("curl-macos-x86_64-{version}.tar.xz")),
        ("windows", "x86_64") => ("curl.exe", format!("curl-windows-x86_64-{version}.tar.xz")),
        ("windows", "aarch64") => ("curl.exe", format!("curl-windows-aarch64-{version}.tar.xz")),
        _ => panic!("unsupported target for static curl release: {os}/{arch}"),
    }
}

fn download(url: &str, dest: &Path) {
    let dest_str = dest.to_str().expect("non-UTF-8 path");

    // Try curl, then wget, then python3 urllib.
    if let Ok(st) = Command::new("curl")
        .args(["-fsSL", url, "-o", dest_str])
        .status()
        && st.success()
    {
        return;
    }

    if let Ok(st) = Command::new("wget")
        .args(["-qO", dest_str, url])
        .status()
        && st.success()
    {
        return;
    }

    let py = "import sys, urllib.request; urllib.request.urlretrieve(sys.argv[1], sys.argv[2])";
    if let Ok(st) = Command::new("python3")
        .args(["-c", py, url, dest_str])
        .status()
        && st.success()
    {
        return;
    }

    panic!("failed to download official curl release from {url}");
}

fn extract_binary(archive: &Path, member: &str, dest: &Path) {
    let extract_dir = dest.with_extension("extract");
    let _ = fs::remove_dir_all(&extract_dir);
    fs::create_dir_all(&extract_dir).expect("create extract dir");

    let status = Command::new("tar")
        .arg("-xJf")
        .arg(archive)
        .arg("-C")
        .arg(&extract_dir)
        .arg(member)
        .status();

    let extracted = extract_dir.join(member);
    if !matches!(status, Ok(s) if s.success()) || !extracted.is_file() {
        // Fallback to python3 tarfile (handles xz without external tar).
        let py = "import sys, tarfile\n\
                  with tarfile.open(sys.argv[1], 'r:xz') as tf:\n\
                      f = tf.extractfile(sys.argv[2])\n\
                      open(sys.argv[3], 'wb').write(f.read())\n";
        let py_status = Command::new("python3")
            .args([
                "-c",
                py,
                archive.to_str().unwrap(),
                member,
                dest.to_str().unwrap(),
            ])
            .status()
            .expect("failed to invoke tar or python3 to extract curl archive");
        assert!(py_status.success(), "failed to extract {member} from archive");
    } else {
        fs::rename(&extracted, dest)
            .or_else(|_| fs::copy(&extracted, dest).map(|_| ()))
            .expect("move extracted curl binary");
    }

    let _ = fs::remove_dir_all(&extract_dir);
}

fn main() {
    println!("cargo:rerun-if-env-changed=CURL_VERSION");
    println!("cargo:rerun-if-env-changed=CURL_BIN");

    let version = env::var("CURL_VERSION")
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| DEFAULT_CURL_VERSION.to_owned());
    println!("cargo:rustc-env=KAKKO_CURL_VERSION={version}");

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR not set"));
    let dst = out_dir.join("curl.bin");

    if let Ok(explicit) = env::var("CURL_BIN")
        && !explicit.is_empty()
    {
        let src = fs::canonicalize(&explicit)
            .unwrap_or_else(|e| panic!("CURL_BIN={explicit:?} is not accessible: {e}"));
        println!("cargo:rerun-if-changed={}", src.display());
        let _ = fs::remove_file(&dst); fs::copy(&src, &dst).expect("copy CURL_BIN");
        return;
    }

    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let (member, asset_name) = release_asset(&os, &arch, &version);

    let cached_bin = out_dir.join(format!("curl-{version}-{os}-{arch}.bin"));
    if !cached_bin.is_file() {
        let url = format!(
            "https://github.com/stunnel/static-curl/releases/download/{version}/{asset_name}"
        );
        let archive = out_dir.join(&asset_name);
        download(&url, &archive);
        extract_binary(&archive, member, &cached_bin);
        let _ = fs::remove_file(&archive);
    }

    let _ = fs::remove_file(&dst); fs::copy(&cached_bin, &dst).expect("copy cached curl binary to OUT_DIR/curl.bin");
}
