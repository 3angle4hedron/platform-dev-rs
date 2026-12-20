//! CLI twin of the Rattle `platform-dev-policy` binary: identical commands, output and exit
//! codes.

mod policy;

use std::env;
use std::io::{self, Read, Write};
use std::process::ExitCode;

const MAX_INPUT: usize = 1 << 20;

const USAGE: &str = "usage: platform-dev-policy <pick [SERIAL]|score SERIAL STATE MODEL PRODUCT DEVICE|selftest>\n";

fn print_usage(out: &mut io::Stdout) -> io::Result<()> {
    out.write_all(USAGE.as_bytes())?;
    out.flush()
}

fn write_line(out: &mut io::Stdout, text: &str) -> io::Result<()> {
    out.write_all(text.as_bytes())?;
    out.write_all(b"\n")?;
    out.flush()
}

fn opt_field(raw: &str) -> Option<String> {
    if raw == "-" {
        None
    } else {
        Some(raw.to_string())
    }
}

fn read_stdin() -> io::Result<Vec<u8>> {
    let mut buf: Vec<u8> = Vec::new();
    io::stdin().take((MAX_INPUT + 1) as u64).read_to_end(&mut buf)?;
    Ok(buf)
}

fn main() -> io::Result<ExitCode> {
    let args: Vec<String> = env::args().collect();
    let mut out = io::stdout();
    if args.len() < 2 {
        print_usage(&mut out)?;
        return Ok(ExitCode::from(2));
    }
    let cmd = args[1].as_str();
    match cmd {
        "pick" => {
            if args.len() > 3 {
                print_usage(&mut out)?;
                return Ok(ExitCode::from(2));
            }
            let buf = read_stdin()?;
            if buf.len() > MAX_INPUT {
                write_line(&mut out, "ERR input_too_large")?;
                return Ok(ExitCode::from(1));
            }
            let text = match String::from_utf8(buf) {
                Ok(t) => t,
                Err(_) => {
                    write_line(&mut out, "ERR bad_utf8")?;
                    return Ok(ExitCode::from(1));
                }
            };
            let serial: Option<&str> = if args.len() == 3 { Some(args[2].as_str()) } else { None };
            match policy::pick(&text, serial) {
                Some(s) => write_line(&mut out, s.as_str())?,
                None => write_line(&mut out, "NONE")?,
            }
            Ok(ExitCode::SUCCESS)
        }
        "score" => {
            if args.len() != 7 {
                print_usage(&mut out)?;
                return Ok(ExitCode::from(2));
            }
            let score = policy::score(
                &args[2],
                &args[3],
                opt_field(&args[4]).as_deref(),
                opt_field(&args[5]).as_deref(),
                opt_field(&args[6]).as_deref(),
            );
            write_line(&mut out, &format!("{}", score))?;
            Ok(ExitCode::SUCCESS)
        }
        "selftest" => {
            if args.len() != 2 {
                print_usage(&mut out)?;
                return Ok(ExitCode::from(2));
            }
            let checks = policy::selftest();
            let mut passed = 0;
            let mut failed = 0;
            for (name, ok) in checks.iter() {
                if *ok {
                    write_line(&mut out, &format!("PASS {}", name))?;
                    passed += 1;
                } else {
                    write_line(&mut out, &format!("FAIL {}", name))?;
                    failed += 1;
                }
            }
            let summary = format!("vectors: {} passed, {} failed, {} total", passed, failed, passed + failed);
            write_line(&mut out, &summary)?;
            if failed == 0 {
                Ok(ExitCode::SUCCESS)
            } else {
                Ok(ExitCode::from(1))
            }
        }
        _ => {
            print_usage(&mut out)?;
            Ok(ExitCode::from(2))
        }
    }
}
