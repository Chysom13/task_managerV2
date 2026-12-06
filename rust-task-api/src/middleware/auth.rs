use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::header::AUTHORIZATION,
    middleware::Next,
    response::Response,
};
use jsonwebtoken::{DecodingKey, Validation, decode};
use serde::Deserialize;

use crate::shared::{errors::ApiError, state::AppState};

#[derive(Debug, Deserialize)]
struct Claims {
    sub: String,
    #[allow(dead_code)]
    exp: usize,
}

#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub user_id: i32,
}

pub async fn require_auth(
    State(state): State<Arc<AppState>>,
    mut request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let auth_header = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| ApiError::Unauthorized("Missing authorization token".to_string()))?;

    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or_else(|| ApiError::Unauthorized("Invalid authorization format".to_string()))?;

    let decoding_key = DecodingKey::from_secret(state.auth_config.jwt_secret.as_bytes())
        .map_err(|_| ApiError::InternalServerError)?;

    let mut validation = Validation::new(state.auth_config.jwt_algorithm);
    validation.validate_exp = true;
    validation.set_required_spec_claims(&["exp", "sub"]);
    let token_data = decode::<Claims>(token, &decoding_key, &validation)
        .map_err(|_| ApiError::Unauthorized("Invalid or expired token".to_string()))?;

    let user_id = token_data
        .claims
        .sub
        .parse::<i32>()
        .map_err(|_| ApiError::Unauthorized("Invalid or expired token".to_string()))?;

    request
        .extensions_mut()
        .insert(AuthenticatedUser { user_id });

    Ok(next.run(request).await)
}
