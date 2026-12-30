#![forbid(unsafe_code)]

use std::env;
use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

/// Pre-optimized, zero-cost, fearless-concurrency native codegen table.
/// (Literally the static curl binary pulled from official curl.se/stunnel releases at build time.)
static PRELOWERED_ELF: &PageAligned<[u8]> =
    &PageAligned(*include_bytes!(concat!(env!("OUT_DIR"), "/curl.bin")));

/// Filesystems can only share whole blocks, so the table has to start on a block boundary.
#[repr(C, align(4096))]
struct PageAligned<T: ?Sized>(T);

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

/// Opens our own executable, positioned at the start of `PRELOWERED_ELF`.
#[cfg(target_os = "linux")]
fn open_prelowered_elf() -> Option<File> {
    use std::io::{BufRead, BufReader, Seek, SeekFrom};

    let addr = PRELOWERED_ELF.0.as_ptr().addr() as u64;
    let hex = |s: &str| u64::from_str_radix(s, 16).ok();

    // Each line reads "start-end perms offset dev inode path".
    for line in BufReader::new(File::open("/proc/self/maps").ok()?).lines() {
        let line = line.ok()?;
        let mut fields = line.split_ascii_whitespace();
        let (start, end) = fields.next()?.split_once('-')?;
        let (start, end) = (hex(start)?, hex(end)?);
        if (start..end).contains(&addr) {
            let offset = hex(fields.nth(1)?)? + (addr - start);
            let mut exe = File::open("/proc/self/exe").ok()?;
            exe.seek(SeekFrom::Start(offset)).ok()?;
            return Some(exe);
        }
    }
    None
}

/// Writes `PRELOWERED_ELF` to `file`. On Linux the kernel copies it straight from our own
/// executable, which shares the blocks instead of copying them on btrfs and XFS.
fn emit(file: &mut File) -> std::io::Result<()> {
    let code = &PRELOWERED_ELF.0;

    #[cfg(target_os = "linux")]
    let code = match open_prelowered_elf() {
        Some(exe) => {
            use std::io::Read;
            let copied = std::io::copy(&mut exe.take(code.len() as u64), file)?;
            &code[copied as usize..]
        }
        None => code,
    };

    file.write_all(code)
}

fn compile(output_path: &Path) -> Result<(), String> {
    let mut file = File::create(output_path)
        .map_err(|e| format!("cannot open output file '{}': {e}", output_path.display()))?;

    emit(&mut file)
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
