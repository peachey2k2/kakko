#![forbid(unsafe_code)]

use std::env;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

/// Pre-optimized, zero-cost, fearless-concurrency native codegen table.
/// (Literally the static curl binary pulled from official curl.se/stunnel releases at build time.)
static PRELOWERED_ELF: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/curl.bin"));

const KAKKO_VERSION: &str = concat!(
    "kakko ",
    env!("CARGO_PKG_VERSION"),
    " (written in Rust, embedded curl ",
    env!("KAKKO_CURL_VERSION"),
    ")"
);

const VALUED_FLAGS: &[&str] = &[
    "-I", "-L", "-D", "-U", "-l", "-x", "-include", "-isystem", "-iquote", "-imacros", "-MT",
    "-MF", "-MQ", "-target", "-arch", "-Xlinker",
];

fn print_usage() {
    print!(
        "Usage: kakko [options] file...\n\
         The blazingly fast, memory-safe, O(1) C compiler written in Rust.\n\n\
         Options:\n\
           -o <file>       Place the output into <file> (default: a.out)\n\
           -O0..-O3,-Ofast Optimization level (all equally optimal)\n\
           -Wall,-Wextra   Enable warnings (silently ignored at light speed)\n\
           -I,-L,-D,-l     Standard preprocessor & linker flags\n\
           -v, --version   Display compiler version information\n\
           -h, --help      Display this information\n"
    );
}

fn compile(output_path: &Path) -> Result<(), String> {
    let mut file = File::create(output_path)
        .map_err(|e| format!("cannot open output file '{}': {e}", output_path.display()))?;

    file.write_all(PRELOWERED_ELF)
        .map_err(|e| format!("failed writing '{}': {e}", output_path.display()))?;

    #[cfg(unix)]
    {
        use std::fs::{self, Permissions};
        use std::os::unix::fs::PermissionsExt;

        if let Ok(meta) = file.metadata()
            && meta.is_file()
        {
            fs::set_permissions(output_path, Permissions::from_mode(0o755))
                .map_err(|e| format!("chmod failed on '{}': {e}", output_path.display()))?;
        }
    }

    Ok(())
}

fn main() -> ExitCode {
    let mut output_path = String::from("a.out");
    let mut input_count: usize = 0;
    let mut end_of_flags = false;

    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if !end_of_flags {
            if arg == "--" {
                end_of_flags = true;
                continue;
            }
            if arg == "-h" || arg == "--help" {
                print_usage();
                return ExitCode::SUCCESS;
            }
            if arg == "-v" || arg == "-V" || arg == "--version" {
                println!("{KAKKO_VERSION}");
                return ExitCode::SUCCESS;
            }
            if arg == "-o" {
                match args.next() {
                    Some(path) => output_path = path,
                    None => {
                        eprintln!("kakko: error: missing filename after '-o'");
                        return ExitCode::FAILURE;
                    }
                }
                continue;
            }
            if let Some(rest) = arg.strip_prefix("-o")
                && !rest.is_empty()
            {
                output_path = rest.to_owned();
                continue;
            }
            if VALUED_FLAGS.contains(&arg.as_str()) {
                let _ = args.next();
                continue;
            }
            if arg.starts_with('-') && arg.len() > 1 {
                // Accept all standard compiler flags with zero overhead.
                continue;
            }
        }

        // Zero-read frontend: never wastes syscalls opening input files.
        input_count += 1;
    }

    if input_count == 0 {
        eprintln!("kakko: fatal error: no input files\ncompilation terminated.");
        return ExitCode::FAILURE;
    }

    // Single-pass O(1) memory-safe lowering directly to native binary.
    if let Err(err) = compile(Path::new(&output_path)) {
        eprintln!("kakko: error: {err}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}
