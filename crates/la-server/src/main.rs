//! Binary entrypoint for the Looseleaf AFFiNE local server.

fn main() {
    println!(
        "{} v{} (scaffold; default bind {})",
        la_server::CRATE_NAME,
        env!("CARGO_PKG_VERSION"),
        la_server::DEFAULT_BIND_ADDR
    );
}
