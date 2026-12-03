use std::{
    future::Future,
    path::{Path, PathBuf},
    pin::Pin,
};

use tokio::fs;
use uuid::Uuid;

use crate::error::AppError;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Pluggable storage abstraction (swap `LocalStorage` for S3/MinIO later without changing services).
#[allow(dead_code)]
pub trait StorageProvider: Send + Sync {
    fn put(&self, key: &str, bytes: &[u8]) -> BoxFuture<'_, Result<String, AppError>>;
    fn get(&self, key: &str) -> BoxFuture<'_, Result<Vec<u8>, AppError>>;
    fn delete(&self, key: &str) -> BoxFuture<'_, Result<(), AppError>>;
}

/// Safe local-disk storage provider with path-traversal protection.
#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct LocalStorage {
    base_dir: PathBuf,
}

#[allow(dead_code)]
impl LocalStorage {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    pub fn safe_filename(ext: &str) -> String {
        let clean_ext = ext.trim().trim_start_matches('.');
        if clean_ext.is_empty() {
            Uuid::new_v4().to_string()
        } else {
            format!("{}.{}", Uuid::new_v4(), clean_ext)
        }
    }

    fn resolve_safe_path(&self, key: &str) -> Result<PathBuf, AppError> {
        let trimmed = key.trim().trim_start_matches('/');
        if trimmed.is_empty() || trimmed.contains("..") || Path::new(trimmed).is_absolute() {
            return Err(AppError::BadRequest("Invalid storage key".to_string()));
        }
        Ok(self.base_dir.join(trimmed))
    }
}

impl StorageProvider for LocalStorage {
    fn put(&self, key: &str, bytes: &[u8]) -> BoxFuture<'_, Result<String, AppError>> {
        let key_owned = key.to_string();
        let data = bytes.to_vec();
        Box::pin(async move {
            let path = self.resolve_safe_path(&key_owned)?;
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent)
                    .await
                    .map_err(|e| AppError::Internal(format!("Storage mkdir error: {e}")))?;
            }
            fs::write(&path, &data)
                .await
                .map_err(|e| AppError::Internal(format!("Storage write error: {e}")))?;
            Ok(key_owned)
        })
    }

    fn get(&self, key: &str) -> BoxFuture<'_, Result<Vec<u8>, AppError>> {
        let key_owned = key.to_string();
        Box::pin(async move {
            let path = self.resolve_safe_path(&key_owned)?;
            fs::read(&path)
                .await
                .map_err(|_| AppError::NotFound(format!("File '{key_owned}' not found")))
        })
    }

    fn delete(&self, key: &str) -> BoxFuture<'_, Result<(), AppError>> {
        let key_owned = key.to_string();
        Box::pin(async move {
            let path = self.resolve_safe_path(&key_owned)?;
            if path.exists() {
                fs::remove_file(&path)
                    .await
                    .map_err(|e| AppError::Internal(format!("Storage delete error: {e}")))?;
            }
            Ok(())
        })
    }
}
