//! Binary entrypoint for `la-mcp` (newline-delimited JSON-RPC 2.0 MCP stdio server).

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

use la_engine::Engine;
use la_mcp::handle_jsonrpc_message;

const DEFAULT_DATA_DIR: &str = "./.la-data";

fn print_help() {
    eprintln!(
        "Looseleaf AFFiNE MCP Server (v{})\n\n\
         USAGE:\n\
           la-mcp [OPTIONS]\n\n\
         OPTIONS:\n\
           --data-dir <PATH>   Local SQLite & blob directory (env: LA_DATA_DIR, default: {DEFAULT_DATA_DIR})\n\
           -h, --help          Show this help message",
        env!("CARGO_PKG_VERSION")
    );
}

fn parse_data_dir(args: impl IntoIterator<Item = String>) -> Result<Option<PathBuf>, String> {
    let mut data_dir = std::env::var("LA_DATA_DIR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_DATA_DIR));

    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        if arg == "-h" || arg == "--help" {
            print_help();
            return Ok(None);
        } else if let Some(val) = arg.strip_prefix("--data-dir=") {
            data_dir = PathBuf::from(val);
        } else if arg == "--data-dir" {
            let val = iter
                .next()
                .ok_or_else(|| "missing value for --data-dir".to_owned())?;
            data_dir = PathBuf::from(val);
        } else {
            return Err(format!("unrecognized argument: '{arg}'"));
        }
    }
    Ok(Some(data_dir))
}

fn main() -> ExitCode {
    let data_dir = match parse_data_dir(std::env::args().skip(1)) {
        Ok(Some(path)) => path,
        Ok(None) => return ExitCode::SUCCESS,
        Err(msg) => {
            eprintln!("error: {msg}");
            return ExitCode::FAILURE;
        }
    };

    let engine = match Engine::open(&data_dir) {
        Ok(eng) => eng,
        Err(err) => {
            eprintln!("error: failed to open engine at {}: {err}", data_dir.display());
            return ExitCode::FAILURE;
        }
    };

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    for line_res in stdin.lock().lines() {
        let line = match line_res {
            Ok(l) => l,
            Err(err) => {
                eprintln!("error: stdin read failed: {err}");
                return ExitCode::FAILURE;
            }
        };
        if let Some(resp) = handle_jsonrpc_message(&engine, &line) {
            if let Err(err) = serde_json::to_writer(&mut out, &resp) {
                eprintln!("error: stdout write failed: {err}");
                return ExitCode::FAILURE;
            }
            if let Err(err) = out.write_all(b"\n").and_then(|()| out.flush()) {
                eprintln!("error: stdout flush failed: {err}");
                return ExitCode::FAILURE;
            }
        }
    }

    ExitCode::SUCCESS
}
