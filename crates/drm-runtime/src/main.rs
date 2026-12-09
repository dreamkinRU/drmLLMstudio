#![forbid(unsafe_code)]

use drm_runtime::{Runtime, RuntimeError};
use std::process::ExitCode;

fn self_check() -> Result<(), RuntimeError> {
    let mut runtime = Runtime::new();
    runtime.start()?;
    let status = runtime.status();
    println!(
        "core.state={} model_required={}",
        status.state.as_str(),
        status.model_required
    );
    runtime.shutdown()?;
    println!("core.state={}", runtime.status().state.as_str());
    Ok(())
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let command = args.next();
    if args.next().is_some() {
        eprintln!("usage: drm-core-smoke [self-check|--help]");
        return ExitCode::from(2);
    }
    match command.as_deref() {
        None => run_smoke(),
        Some(value) if value == "self-check" => run_smoke(),
        Some(value) if value == "--help" || value == "-h" => {
            println!("usage: drm-core-smoke [self-check|--help]");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("usage: drm-core-smoke [self-check|--help]");
            ExitCode::from(2)
        }
    }
}

fn run_smoke() -> ExitCode {
    match self_check() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
