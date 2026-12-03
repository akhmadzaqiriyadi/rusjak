use std::env;

use secrecy::{ExposeSecret, SecretString};

/// Application configuration loaded from environment variables (.env supported).
#[derive(Clone, Debug)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub env: String,
    pub database_url: String,
    pub db_max_connections: u32,
    pub redis_url: Option<String>,
    pub cors_allowed_origins: Vec<String>,
    pub jwt_secret: SecretString,
    pub jwt_expires_in_hours: i64,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let _ = dotenvy::dotenv();

        let host = env::var("APP_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
        let port = env::var("APP_PORT")
            .ok()
            .and_then(|v| v.parse::<u16>().ok())
            .unwrap_or(8080);
        let env = env::var("APP_ENV").unwrap_or_else(|_| "development".to_string());
        let database_url = env::var("DATABASE_URL")
            .map_err(|_| "DATABASE_URL must be set in environment or .env".to_string())?;
        let db_max_connections = env::var("DB_MAX_CONNECTIONS")
            .ok()
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(10);
        let redis_url = env::var("REDIS_URL")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());
        let cors_allowed_origins = env::var("CORS_ALLOWED_ORIGINS")
            .ok()
            .map(|v| {
                v.split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let raw_jwt_secret = env::var("JWT_SECRET")
            .unwrap_or_else(|_| "dev-insecure-secret-change-in-production".to_string());
        let jwt_expires_in_hours = env::var("JWT_EXPIRES_IN_HOURS")
            .ok()
            .and_then(|v| v.parse::<i64>().ok())
            .unwrap_or(24);

        let config = Self {
            host,
            port,
            env,
            database_url,
            db_max_connections,
            redis_url,
            cors_allowed_origins,
            jwt_secret: SecretString::from(raw_jwt_secret),
            jwt_expires_in_hours,
        };

        let secret_val = config.jwt_secret.expose_secret();
        if config.is_production()
            && (secret_val.len() < 32
                || secret_val.contains("dev-insecure")
                || secret_val.contains("REPLACE_WITH"))
        {
            return Err(
                "Production mode requires a strong JWT_SECRET (at least 32 characters)".to_string(),
            );
        }

        Ok(config)
    }

    pub fn bind_addr(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }

    pub fn is_production(&self) -> bool {
        self.env.eq_ignore_ascii_case("production")
    }
}
