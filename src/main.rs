#![cfg_attr(not(test), deny(clippy::unwrap_used))]

mod config;
mod docs;
mod error;
mod handlers;
mod jobs;
mod middleware;
mod models;
mod repositories;
mod routes;
mod services;
mod state;
mod telemetry;
mod utils;

use std::{net::SocketAddr, time::Duration};

use sqlx::postgres::PgPoolOptions;
use tokio::signal;

use config::AppConfig;
use state::AppState;

#[tokio::main]
async fn main() {
    let config = AppConfig::from_env().expect("invalid configuration");
    telemetry::init_tracing(config.is_production());
    let _ = middleware::metrics::init_metrics_recorder();

    let db = PgPoolOptions::new()
        .max_connections(config.db_max_connections)
        .min_connections(2)
        .acquire_timeout(Duration::from_secs(5))
        .idle_timeout(Duration::from_secs(300))
        .connect(&config.database_url)
        .await
        .expect("failed to connect to PostgreSQL");

    sqlx::migrate!("./migrations")
        .run(&db)
        .await
        .expect("failed to run database migrations");

    let redis = match &config.redis_url {
        Some(url) => match redis::Client::open(url.as_str()) {
            Ok(client) => match client.get_connection_manager().await {
                Ok(mgr) => {
                    tracing::info!("connected to Redis");
                    Some(mgr)
                }
                Err(err) => {
                    tracing::warn!(error = %err, "Redis unreachable, running without cache");
                    None
                }
            },
            Err(err) => {
                tracing::warn!(error = %err, "Invalid REDIS_URL, running without cache");
                None
            }
        },
        None => None,
    };

    let _scheduler = match jobs::start_scheduler().await {
        Ok(s) => {
            tracing::info!("background cron scheduler started");
            Some(s)
        }
        Err(err) => {
            tracing::warn!(error = %err, "failed to start background scheduler");
            None
        }
    };

    let addr = config.bind_addr();
    let state = AppState::new(db, redis, config);
    let app = routes::create_router(state);

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind TCP listener");

    tracing::info!(%addr, "rusjak server listening (Scalar docs at /docs)");

    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(shutdown_signal())
    .await
    .expect("server error");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("shutdown signal received, draining connections");
}

#[cfg(test)]
mod tests {
    use std::str::FromStr;

    use chrono::Utc;
    use dashmap::DashMap;
    use uuid::Uuid;

    use crate::{
        models::pocket::{CreatePocketRequest, Pocket},
        utils::{
            enums::PocketCategory,
            export::{
                export_pockets_csv, export_pockets_xlsx, parse_pockets_xlsx, total_balance_parallel,
            },
            jwt, password,
            query::{
                build_pagination_meta, parse_date_range, resolve_pagination, resolve_sort,
                sanitize_like_search,
            },
            validation::validate_dto,
        },
    };

    #[test]
    fn test_password_hash_and_verify() {
        let hash = password::hash_password("supersecret123").expect("hash should succeed");
        assert!(password::verify_password("supersecret123", &hash).unwrap());
        assert!(!password::verify_password("wrongpass", &hash).unwrap());
    }

    #[test]
    fn test_jwt_sign_and_verify() {
        let user_id = Uuid::new_v4();
        let token = jwt::sign_token(user_id, "zaqi@example.com", "admin", "my-secret", 1)
            .expect("sign token");
        let claims = jwt::verify_token(&token, "my-secret").expect("verify token");
        assert_eq!(claims.sub, user_id);
        assert_eq!(claims.email, "zaqi@example.com");
        assert_eq!(claims.role, "admin");
    }

    #[test]
    fn test_validator_rejects_negative_balance() {
        let req = CreatePocketRequest {
            name: "Harian".to_string(),
            balance: -100,
        };
        assert!(validate_dto(&req).is_err());
    }

    #[test]
    fn test_strum_enum_conversion() {
        assert_eq!(PocketCategory::Daily.to_string(), "daily");
        assert_eq!(
            PocketCategory::from_str("shopping").unwrap(),
            PocketCategory::Shopping
        );
    }

    #[test]
    fn test_dashmap_and_export_helpers() {
        let cache = DashMap::new();
        cache.insert("k1".to_string(), "v1".to_string());
        assert_eq!(cache.get("k1").unwrap().value(), "v1");

        let now = Utc::now();
        let pockets = vec![
            Pocket {
                id: Uuid::new_v4(),
                user_id: None,
                name: "Harian".to_string(),
                balance: 864_000,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
            Pocket {
                id: Uuid::new_v4(),
                user_id: None,
                name: "Tabungan".to_string(),
                balance: 1_466_476,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
        ];

        assert_eq!(total_balance_parallel(&pockets), 2_330_476);

        let csv_bytes = export_pockets_csv(&pockets).expect("csv export should succeed");
        let csv_str = String::from_utf8(csv_bytes).unwrap();
        assert!(csv_str.contains("Harian"));

        let xlsx_bytes = export_pockets_xlsx(&pockets).expect("xlsx export should succeed");
        assert!(!xlsx_bytes.is_empty());

        // Round-trip XLSX import test using `calamine`
        let mut wb = rust_xlsxwriter::Workbook::new();
        let ws = wb.add_worksheet();
        ws.write_string(0, 0, "name").unwrap();
        ws.write_string(0, 1, "balance").unwrap();
        ws.write_string(1, 0, "Belanja").unwrap();
        ws.write_number(1, 1, 384_745.0).unwrap();
        let buf = wb.save_to_buffer().unwrap();

        let parsed = parse_pockets_xlsx(&buf).expect("xlsx parse should succeed");
        assert_eq!(parsed, vec![("Belanja".to_string(), 384_745)]);
    }

    #[test]
    fn test_reusable_query_utils() {
        // Pagination clamping
        let bounds = resolve_pagination(0, 99_999);
        assert_eq!(bounds.page, 1);
        assert_eq!(bounds.limit, 10_000);
        assert_eq!(bounds.offset, 0);

        let meta = build_pagination_meta(resolve_pagination(2, 10), 25);
        assert_eq!(meta.total_pages, 3);

        // LIKE wildcard sanitization
        assert_eq!(sanitize_like_search(Some("   ")), None);
        assert_eq!(
            sanitize_like_search(Some(" 50%_off\\test ")),
            Some("%50\\%\\_off\\\\test%".to_string())
        );

        // Sort whitelist
        let wl = &[("name", "name"), ("balance", "balance")];
        assert_eq!(
            resolve_sort(Some("balance"), Some("asc"), wl, "created_at"),
            ("balance", "ASC")
        );
        assert_eq!(
            resolve_sort(Some("DROP TABLE users"), Some("invalid"), wl, "created_at"),
            ("created_at", "DESC")
        );

        // Date range validation
        assert!(
            parse_date_range(Some("2026-12-01T00:00:00Z"), Some("2026-12-02T00:00:00Z")).is_ok()
        );
        assert!(
            parse_date_range(Some("2026-12-05T00:00:00Z"), Some("2026-12-01T00:00:00Z")).is_err()
        );
    }

    #[test]
    fn test_dynamic_rbac_can_access() {
        let user_roles = vec!["user".to_string()];
        let user_perms = vec!["pockets:read".to_string(), "pockets:create".to_string()];
        assert!(crate::services::rbac::can_access(
            &user_roles,
            &user_perms,
            "pockets:read"
        ));
        assert!(!crate::services::rbac::can_access(
            &user_roles,
            &user_perms,
            "rbac:manage"
        ));

        let admin_roles = vec!["admin".to_string()];
        assert!(crate::services::rbac::can_access(
            &admin_roles,
            &[],
            "rbac:manage"
        ));
    }

    #[tokio::test]
    async fn test_http_router_auth_guard_and_docs() {
        use axum::{
            body::Body,
            http::{Request, StatusCode},
        };
        use secrecy::SecretString;
        use sqlx::postgres::PgPoolOptions;
        use tower::ServiceExt;

        let lazy_pool = PgPoolOptions::new()
            .connect_lazy("postgres://postgres:postgres@127.0.0.1:5432/rusjak_dev")
            .expect("valid lazy pool url");

        let config = crate::config::AppConfig {
            host: "127.0.0.1".to_string(),
            port: 8080,
            env: "test".to_string(),
            database_url: "postgres://postgres:postgres@127.0.0.1:5432/rusjak_dev".to_string(),
            db_max_connections: 1,
            redis_url: None,
            cors_allowed_origins: vec![],
            jwt_secret: SecretString::from("test-secret-key-at-least-32-chars!!".to_string()),
            jwt_expires_in_hours: 1,
        };

        let state = crate::state::AppState::new(lazy_pool, None, config);
        let app = crate::routes::create_router(state);

        // Protected route without Bearer token -> 401 Unauthorized + strict API CSP & no-store
        let res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/pockets")
                    .header("x-forwarded-for", "127.0.0.1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(res.headers().get("cache-control").unwrap(), "no-store");
        assert_eq!(
            res.headers().get("content-security-policy").unwrap(),
            "default-src 'none'; frame-ancestors 'none'"
        );

        // Scalar OpenAPI Docs -> 200 OK
        let docs_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/docs")
                    .header("x-forwarded-for", "127.0.0.1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(docs_res.status(), StatusCode::OK);

        // Unknown route -> 404 Not Found
        let not_found = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/v1/does-not-exist")
                    .header("x-forwarded-for", "127.0.0.1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(not_found.status(), StatusCode::NOT_FOUND);

        // Prometheus /metrics endpoint -> 200 OK
        let metrics_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/metrics")
                    .header("x-forwarded-for", "127.0.0.1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(metrics_res.status(), StatusCode::OK);

        // Liveness probe -> 200 OK + security headers check
        let live_res = app
            .oneshot(
                Request::builder()
                    .uri("/health/live")
                    .header("x-forwarded-for", "127.0.0.1")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(live_res.status(), StatusCode::OK);
        assert_eq!(
            live_res.headers().get("x-content-type-options").unwrap(),
            "nosniff"
        );
        assert_eq!(live_res.headers().get("x-frame-options").unwrap(), "DENY");
        assert_eq!(
            live_res.headers().get("referrer-policy").unwrap(),
            "no-referrer"
        );
        assert_eq!(live_res.headers().get("x-xss-protection").unwrap(), "0");
        assert_eq!(
            live_res.headers().get("x-dns-prefetch-control").unwrap(),
            "off"
        );
        assert_eq!(
            live_res
                .headers()
                .get("x-permitted-cross-domain-policies")
                .unwrap(),
            "none"
        );
        assert_eq!(
            live_res
                .headers()
                .get("cross-origin-opener-policy")
                .unwrap(),
            "same-origin"
        );
        assert_eq!(
            live_res
                .headers()
                .get("cross-origin-resource-policy")
                .unwrap(),
            "same-site"
        );
        assert!(live_res.headers().get("permissions-policy").is_some());
    }

    #[tokio::test]
    async fn test_local_storage_and_path_traversal_guard() {
        use crate::utils::storage::{LocalStorage, StorageProvider};

        let dir = std::env::temp_dir().join("rusjak_storage_test");
        let storage = LocalStorage::new(&dir);

        // Path traversal must be rejected
        assert!(storage.put("../evil.txt", b"nope").await.is_err());

        // Safe put -> get -> delete
        let key = LocalStorage::safe_filename("txt");
        storage.put(&key, b"hello rusjak").await.unwrap();
        let data = storage.get(&key).await.unwrap();
        assert_eq!(data, b"hello rusjak");
        storage.delete(&key).await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn test_cache_aside_remember_and_invalidate() {
        use std::sync::{
            Arc,
            atomic::{AtomicUsize, Ordering},
        };

        use dashmap::DashMap;

        use crate::utils::cache;

        let fallback = Arc::new(DashMap::new());
        let calls = Arc::new(AtomicUsize::new(0));

        let c1 = calls.clone();
        let v1: String = cache::remember(&None, &fallback, "test:key", 60, || async move {
            c1.fetch_add(1, Ordering::SeqCst);
            Ok("cached_value".to_string())
        })
        .await
        .unwrap();

        let c2 = calls.clone();
        let v2: String = cache::remember(&None, &fallback, "test:key", 60, || async move {
            c2.fetch_add(1, Ordering::SeqCst);
            Ok("should_not_run".to_string())
        })
        .await
        .unwrap();

        assert_eq!(v1, "cached_value");
        assert_eq!(v2, "cached_value");
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        cache::del(&None, &fallback, "test:key").await;
        assert!(
            cache::get_json::<String>(&None, &fallback, "test:key")
                .await
                .is_none()
        );
    }
}
