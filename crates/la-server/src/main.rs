//! Binary entrypoint for the Looseleaf AFFiNE local HTTP server (`la-server`).

use std::process::ExitCode;

use la_server::{DEFAULT_DATA_DIR, DEFAULT_HOST, DEFAULT_PORT, ServerConfig};
use tracing_subscriber::EnvFilter;

fn print_help() {
    println!(
        "Looseleaf AFFiNE local server (v{})\n\n\
         USAGE:\n\
           la-server [OPTIONS]\n\n\
         OPTIONS:\n\
           --host <HOST>         Bind host (env: LA_HOST, default: {DEFAULT_HOST})\n\
           --port <PORT>         Bind TCP port (env: LA_PORT, default: {DEFAULT_PORT})\n\
           --data-dir <PATH>     Local SQLite & blob directory (env: LA_DATA_DIR, default: {DEFAULT_DATA_DIR})\n\
           --web-dir <PATH>      Optional static web bundle directory with SPA index.html fallback (env: LA_WEB_DIR)\n\
           -h, --help            Show this help message",
        env!("CARGO_PKG_VERSION")
    );
}

#[tokio::main]
async fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if raw_args.iter().any(|a| a == "-h" || a == "--help") {
        print_help();
        return ExitCode::SUCCESS;
    }

    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt().with_env_filter(filter).init();

    let config = match ServerConfig::from_env_and_args(raw_args) {
        Ok(cfg) => cfg,
        Err(err) => {
            eprintln!("error: {err}\nRun with --help for usage.");
            return ExitCode::FAILURE;
        }
    };

    if let Err(err) = la_server::serve(config).await {
        tracing::error!(error = %err, "la-server failed");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}
