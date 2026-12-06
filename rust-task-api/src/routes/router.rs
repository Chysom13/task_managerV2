use axum::{
    Json, Router,
    body::Body,
    extract::Request,
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, patch, post, put},
};
use std::sync::Arc;
use tower_http::limit::RequestBodyLimitLayer;

use crate::{
    domains::{auth::handlers as auth_handlers, tasks::handlers as task_handlers},
    middleware::{auth::require_auth, request_metrics::track_active_requests},
    routes::health,
    shared::{rate_limit::rate_limit_middleware, state::AppState},
};

use crate::shared::errors::ErrorResponse;

const REQUEST_BODY_LIMIT_BYTES: usize = 64 * 1024;

async fn fallback_handler() -> impl IntoResponse {
    (
        StatusCode::NOT_FOUND,
        Json(ErrorResponse {
            message: "Endpoint not found".to_string(),
        }),
    )
}

async fn security_headers_middleware(request: Request<Body>, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("strict-origin-when-cross-origin"),
    );
    headers.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    headers.insert(
        header::HeaderName::from_static("permissions-policy"),
        HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
    );
    response
}

pub fn create_router(state: Arc<AppState>) -> Router {
    // Public routes
    let auth_routes = Router::new()
        .route("/auth/register", post(auth_handlers::register_handler))
        .route("/auth/login", post(auth_handlers::login_handler))
        .route("/auth/refresh", post(auth_handlers::refresh_handler))
        .route("/auth/logout", post(auth_handlers::logout_handler))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            rate_limit_middleware,
        ));

    // Protected routes
    let task_routes = Router::new()
        .route(
            "/tasks",
            get(task_handlers::get_tasks_handler).post(task_handlers::create_task_handler),
        )
        .route("/tasks/stats", get(task_handlers::get_task_stats_handler))
        .route(
            "/tasks/{id}",
            put(task_handlers::update_task_handler)
                .patch(task_handlers::patch_task_handler)
                .delete(task_handlers::delete_task_handler),
        )
        .route_layer(middleware::from_fn_with_state(state.clone(), require_auth));

    let protected_auth_routes = Router::new()
        .route("/auth/me", get(auth_handlers::get_current_user_handler))
        .route(
            "/auth/profile",
            patch(auth_handlers::update_profile_handler),
        )
        .route("/auth/logout-all", post(auth_handlers::logout_all_handler))
        .route_layer(middleware::from_fn_with_state(state.clone(), require_auth))
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            rate_limit_middleware,
        ));

    let ops_routes = Router::new()
        .route("/health", get(health::health_handler))
        .route("/ready", get(health::ready_handler));

    auth_routes
        .merge(protected_auth_routes)
        .merge(task_routes)
        .merge(ops_routes)
        .fallback(fallback_handler)
        .method_not_allowed_fallback(|| async {
            (
                StatusCode::METHOD_NOT_ALLOWED,
                Json(ErrorResponse {
                    message: "Method not allowed for this endpoint".to_string(),
                }),
            )
        })
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(RequestBodyLimitLayer::new(REQUEST_BODY_LIMIT_BYTES))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            track_active_requests,
        ))
        .with_state(state)
}
