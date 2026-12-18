//! platform-dev binary: parse args, dispatch, map errors to exit codes.

use std::process::ExitCode;

fn main() -> ExitCode {
    let cli = platform_dev::cli::parse();
    match platform_dev::run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("platform-dev: {}", e.message);
            ExitCode::from(e.code)
        }
    }
}
