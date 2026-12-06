use axum::{
    Extension, Json,
    extract::{ConnectInfo, State},
    http::{HeaderMap, StatusCode, header::SET_COOKIE},
    response::{IntoResponse, Response},
};
use std::{net::SocketAddr, sync::Arc};

use crate::{
    config::auth::AuthConfig,
    domains::auth::{
        models::{
            AccessTokenResponse, LoginUser, MessageResponse, RegisterUser, UpdateProfile,
            UserProfileResponse,
        },
        service,
    },
    middleware::auth::AuthenticatedUser,
    shared::{
        errors::ApiError,
        extractors::AppJson,
        rate_limit::{client_ip, normalize_login_identifier, rate_limited_response},
        state::AppState,
    },
};

fn cookie_value<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    headers
        .get_all(axum::http::header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|raw| raw.split(';'))
        .find_map(|pair| {
            let mut parts = pair.trim().splitn(2, '=');
            let k = parts.next()?.trim();
            let v = parts.next()?.trim();
            if k == name { Some(v) } else { None }
        })
}

fn build_refresh_cookie(config: &AuthConfig, value: &str, max_age: i64) -> String {
    let same_site = match config.refresh_cookie_same_site {
        crate::config::auth::SameSiteSetting::Lax => "Lax",
        crate::config::auth::SameSiteSetting::Strict => "Strict",
        crate::config::auth::SameSiteSetting::None => "None",
    };

    let mut cookie = format!(
        "{}={}; HttpOnly; SameSite={}; Path={}; Max-Age={}",
        config.refresh_cookie_name, value, same_site, config.refresh_cookie_path, max_age
    );
    if config.refresh_cookie_secure {
        cookie.push_str("; Secure");
    }
    cookie
}

fn clear_refresh_cookie(config: &AuthConfig) -> String {
    build_refresh_cookie(config, "", 0)
}

fn validate_cookie_origin(headers: &HeaderMap, config: &AuthConfig) -> Result<(), ApiError> {
    let origin = headers
        .get(axum::http::header::ORIGIN)
        .and_then(|v| v.to_str().ok());

    let Some(origin) = origin else {
        return Err(ApiError::Forbidden("Missing Origin header".to_string()));
    };

    if config.frontend_origins.iter().any(|o| o == origin) {
        Ok(())
    } else {
        Err(ApiError::Forbidden("Invalid Origin header".to_string()))
    }
}

fn with_refresh_cookie(config: &AuthConfig, refresh_token: &str, response: Response) -> Response {
    let cookie = build_refresh_cookie(
        config,
        refresh_token,
        config.refresh_token_max_age_seconds(),
    );
    let mut response = response;
    if let Ok(value) = cookie.parse() {
        response.headers_mut().append(SET_COOKIE, value);
    }
    response
}

fn with_cleared_refresh_cookie(config: &AuthConfig, response: Response) -> Response {
    let cookie = clear_refresh_cookie(config);
    let mut response = response;
    if let Ok(value) = cookie.parse() {
        response.headers_mut().append(SET_COOKIE, value);
    }
    response
}

pub async fn register_handler(
    State(state): State<Arc<AppState>>,
    AppJson(payload): AppJson<RegisterUser>,
) -> Result<Response, ApiError> {
    let session =
        service::register_user_service(&state.user_repository, &state.auth_config, payload).await?;
    let refresh_token = session.tokens.refresh_token.clone();
    let body = service::auth_response_from_session(session);
    let response = (StatusCode::CREATED, Json(body)).into_response();
    Ok(with_refresh_cookie(
        &state.auth_config,
        &refresh_token,
        response,
    ))
}

pub async fn login_handler(
    State(state): State<Arc<AppState>>,
    connect_info: ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    AppJson(payload): AppJson<LoginUser>,
) -> Result<Response, ApiError> {
    let ip = client_ip(
        &headers,
        Some(connect_info.0.ip()),
        state.rate_limiter.config().trust_proxy_headers,
    );
    let account_key = normalize_login_identifier(&payload.email);

    let account_decision = state.rate_limiter.check_login_failure(&account_key);
    let ip_decision = state.rate_limiter.check_login_failure(&format!("ip:{ip}"));
    if !account_decision.allowed || !ip_decision.allowed {
        let retry_after = account_decision
            .retry_after_secs
            .max(ip_decision.retry_after_secs);
        return Ok(rate_limited_response(retry_after));
    }

    match service::login_user_service(&state.user_repository, &state.auth_config, payload).await {
        Ok(session) => {
            state.rate_limiter.clear_login_failures(&account_key);
            state.rate_limiter.clear_login_failures(&format!("ip:{ip}"));
            let refresh_token = session.tokens.refresh_token.clone();
            let body = service::auth_response_from_session(session);
            let response = (StatusCode::OK, Json(body)).into_response();
            Ok(with_refresh_cookie(
                &state.auth_config,
                &refresh_token,
                response,
            ))
        }
        Err(ApiError::Unauthorized(message)) => {
            state.rate_limiter.record_login_failure(&account_key);
            state.rate_limiter.record_login_failure(&format!("ip:{ip}"));
            Err(ApiError::Unauthorized(message))
        }
        Err(err) => Err(err),
    }
}

pub async fn refresh_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    validate_cookie_origin(&headers, &state.auth_config)?;

    let refresh_token = cookie_value(&headers, &state.auth_config.refresh_cookie_name)
        .ok_or_else(|| ApiError::Unauthorized("Missing refresh token".to_string()))?;

    match service::refresh_session_service(
        &state.user_repository,
        &state.auth_config,
        refresh_token,
    )
    .await
    {
        Ok(refreshed) => {
            let body = AccessTokenResponse {
                access_token: refreshed.access.access_token,
                token_type: refreshed.access.token_type,
            };
            let response = (StatusCode::OK, Json(body)).into_response();
            Ok(with_refresh_cookie(
                &state.auth_config,
                &refreshed.refresh_token,
                response,
            ))
        }
        Err(err @ ApiError::Unauthorized(_)) => {
            let response = err.into_response();
            Ok(with_cleared_refresh_cookie(&state.auth_config, response))
        }
        Err(err) => Err(err),
    }
}

pub async fn logout_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    validate_cookie_origin(&headers, &state.auth_config)?;

    let refresh_token = cookie_value(&headers, &state.auth_config.refresh_cookie_name);
    service::logout_service(&state.user_repository, refresh_token).await?;

    let response = (
        StatusCode::OK,
        Json(MessageResponse {
            message: "Logged out successfully".to_string(),
        }),
    )
        .into_response();
    Ok(with_cleared_refresh_cookie(&state.auth_config, response))
}

pub async fn logout_all_handler(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Extension(user): Extension<AuthenticatedUser>,
) -> Result<Response, ApiError> {
    validate_cookie_origin(&headers, &state.auth_config)?;
    service::logout_all_service(&state.user_repository, user.user_id).await?;

    let response = (
        StatusCode::OK,
        Json(MessageResponse {
            message: "All sessions logged out successfully".to_string(),
        }),
    )
        .into_response();
    Ok(with_cleared_refresh_cookie(&state.auth_config, response))
}

pub async fn get_current_user_handler(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<AuthenticatedUser>,
) -> Result<Json<UserProfileResponse>, ApiError> {
    let profile = service::get_current_user_service(&state.user_repository, user.user_id).await?;
    Ok(Json(profile))
}

pub async fn update_profile_handler(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<AuthenticatedUser>,
    AppJson(payload): AppJson<UpdateProfile>,
) -> Result<Json<UserProfileResponse>, ApiError> {
    let profile =
        service::update_profile_service(&state.user_repository, user.user_id, payload).await?;
    Ok(Json(profile))
}
