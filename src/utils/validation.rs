use validator::Validate;

use crate::error::AppError;

/// Validates any `validator::Validate` DTO and returns a clean `400 Bad Request` on failure.
pub fn validate_dto<T: Validate>(payload: &T) -> Result<(), AppError> {
    payload
        .validate()
        .map_err(|e| AppError::BadRequest(format!("Validation failed: {e}")))
}
