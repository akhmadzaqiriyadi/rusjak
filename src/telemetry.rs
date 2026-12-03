use tracing_subscriber::{EnvFilter, fmt};

/// Initialize structured tracing. Uses JSON format in production and pretty format in dev.
pub fn init_tracing(is_production: bool) {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("rusjak=debug,tower_http=info"));

    if is_production {
        fmt()
            .with_env_filter(filter)
            .json()
            .with_current_span(true)
            .init();
    } else {
        fmt().with_env_filter(filter).pretty().init();
    }
}
