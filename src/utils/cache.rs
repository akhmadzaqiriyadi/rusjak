use std::{future::Future, sync::Arc};

use dashmap::DashMap;
use redis::aio::ConnectionManager;
use serde::{Serialize, de::DeserializeOwned};

use crate::error::AppError;

/// Reusable Cache-Aside helper: checks Redis (or DashMap fallback), runs `loader` on miss, and stores with TTL.
#[allow(dead_code)]
pub async fn remember<T, F, Fut>(
    redis: &Option<ConnectionManager>,
    fallback: &Arc<DashMap<String, String>>,
    key: &str,
    ttl_secs: u64,
    loader: F,
) -> Result<T, AppError>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce() -> Fut,
    Fut: Future<Output = Result<T, AppError>>,
{
    if let Some(hit) = get_json::<T>(redis, fallback, key).await {
        return Ok(hit);
    }

    let fresh = loader().await?;
    set_json_ex(redis, fallback, key, &fresh, ttl_secs).await;
    Ok(fresh)
}

pub async fn get_json<T: DeserializeOwned>(
    redis: &Option<ConnectionManager>,
    fallback: &Arc<DashMap<String, String>>,
    key: &str,
) -> Option<T> {
    if let Some(mgr) = redis {
        let mut conn = mgr.clone();
        if let Ok(Some(raw)) = redis::cmd("GET")
            .arg(key)
            .query_async::<Option<String>>(&mut conn)
            .await
            && let Ok(parsed) = serde_json::from_str::<T>(&raw)
        {
            return Some(parsed);
        }
    }

    fallback
        .get(key)
        .and_then(|v| serde_json::from_str::<T>(v.value()).ok())
}

pub async fn set_json_ex<T: Serialize>(
    redis: &Option<ConnectionManager>,
    fallback: &Arc<DashMap<String, String>>,
    key: &str,
    value: &T,
    ttl_secs: u64,
) {
    let Ok(serialized) = serde_json::to_string(value) else {
        return;
    };

    if let Some(mgr) = redis {
        let mut conn = mgr.clone();
        let _: Result<(), _> = redis::cmd("SET")
            .arg(key)
            .arg(&serialized)
            .arg("EX")
            .arg(ttl_secs)
            .query_async(&mut conn)
            .await;
    } else {
        fallback.insert(key.to_string(), serialized);
    }
}

#[allow(dead_code)]
pub async fn del(
    redis: &Option<ConnectionManager>,
    fallback: &Arc<DashMap<String, String>>,
    key: &str,
) {
    fallback.remove(key);
    if let Some(mgr) = redis {
        let mut conn = mgr.clone();
        let _: Result<(), _> = redis::cmd("DEL").arg(key).query_async(&mut conn).await;
    }
}
