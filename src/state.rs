use std::sync::Arc;

use dashmap::DashMap;
use redis::aio::ConnectionManager;
use sqlx::PgPool;

use crate::config::AppConfig;

/// Shared application state injected into Axum handlers.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub redis: Option<ConnectionManager>,
    #[allow(dead_code)]
    pub cache: Arc<DashMap<String, String>>,
    #[allow(dead_code)]
    pub http: reqwest::Client,
    pub config: AppConfig,
}

impl AppState {
    pub fn new(db: PgPool, redis: Option<ConnectionManager>, config: AppConfig) -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("failed to build reqwest client");

        Self {
            db,
            redis,
            cache: Arc::new(DashMap::new()),
            http,
            config,
        }
    }
}
