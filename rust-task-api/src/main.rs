use std::{sync::Arc, time::Duration};

use rust_task_api::{
    config::{auth::AuthConfig, database, server::ServerConfig},
    domains::auth::cleanup::{RefreshTokenCleanupConfig, spawn_refresh_token_cleanup},
    routes::router::create_router,
    shared::{rate_limit::RateLimiter, state::AppState},
};

use axum::http::{
    HeaderValue, Method,
    header::{AUTHORIZATION, CONTENT_TYPE},
};
use tokio::{
    net::TcpListener,
    sync::{oneshot, watch},
};
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::{DefaultMakeSpan, DefaultOnRequest, DefaultOnResponse, TraceLayer};
use tracing::{Level, error, info, warn};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,sqlx=debug")),
        )
        .init();

    let auth_config = AuthConfig::from_env().expect("Invalid auth configuration");
    let server_config = ServerConfig::from_env()
        .unwrap_or_else(|err| panic!("Invalid server configuration: {err}"));

    let allowed_origins: Vec<HeaderValue> = auth_config
        .frontend_origins
        .iter()
        .map(|origin| {
            origin
                .parse::<HeaderValue>()
                .unwrap_or_else(|_| panic!("Invalid FRONTEND_ORIGINS value: {origin}"))
        })
        .collect();

    let cors_layer = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .allow_credentials(true);

    let pool = database::create_pool()
        .await
        .expect("Failed to connect to database");

    database::ping_pool(&pool)
        .await
        .expect("Database readiness check failed during startup");

    let rate_limiter = Arc::new(RateLimiter::new(auth_config.rate_limit.clone()));
    let cleanup_config = RefreshTokenCleanupConfig {
        enabled: auth_config.refresh_cleanup_enabled,
        interval_secs: auth_config.refresh_cleanup_interval_secs,
        retention_days: auth_config.refresh_cleanup_retention_days,
        batch_size: auth_config.refresh_cleanup_batch_size,
    };
    let state = Arc::new(AppState::new(pool, auth_config, rate_limiter));
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let cleanup_handle =
        spawn_refresh_token_cleanup(state.user_repository.clone(), cleanup_config, shutdown_rx);

    let trace_layer = TraceLayer::new_for_http()
        .make_span_with(DefaultMakeSpan::new().level(Level::DEBUG))
        .on_request(DefaultOnRequest::new().level(Level::INFO))
        .on_response(DefaultOnResponse::new().level(Level::INFO));

    let app = create_router(Arc::clone(&state))
        .layer(cors_layer)
        .layer(trace_layer);

    let bind_addr = server_config.socket_addr();
    let listener = TcpListener::bind(bind_addr)
        .await
        .unwrap_or_else(|err| panic!("Failed to bind address {bind_addr}: {err}"));

    info!(address = %bind_addr, "Server listening");

    let graceful_shutdown_timeout = Duration::from_secs(30);
    let (shutdown_signal_tx, shutdown_signal_rx) = oneshot::channel::<&'static str>();

    let server = axum::serve(
        listener,
        app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let signal = shutdown_signal_rx.await.unwrap_or("unknown");
        info!(signal, "Graceful shutdown signal received");
    });

    let server_handle = tokio::spawn(server.into_future());
    let server_join = async move {
        match server_handle.await {
            Ok(result) => result,
            Err(err) => Err(std::io::Error::other(format!(
                "server task join failed: {err}"
            ))),
        }
    };
    tokio::pin!(server_join);

    let drained = tokio::select! {
        result = &mut server_join => {
            match result {
                Ok(()) => {
                    error!("HTTP server completed unexpectedly before shutdown signal");
                }
                Err(err) => {
                    error!(%err, "Server failed before shutdown signal");
                }
            }
            false
        }
        signal = shutdown_signal() => {
            let _ = shutdown_signal_tx.send(signal);

            match tokio::time::timeout(graceful_shutdown_timeout, &mut server_join).await {
                Ok(Ok(())) => {
                    info!(
                        timeout_secs = graceful_shutdown_timeout.as_secs(),
                        "HTTP server drained successfully after shutdown signal"
                    );
                    true
                }
                Ok(Err(err)) => {
                    error!(%err, "Server failed during graceful shutdown");
                    false
                }
                Err(_) => {
                    warn!(
                        timeout_secs = graceful_shutdown_timeout.as_secs(),
                        active_requests = state.active_request_count(),
                        "Graceful shutdown timed out before HTTP server drained; proceeding with background task shutdown"
                    );
                    false
                }
            }
        }
    };

    if drained {
        info!("Background task shutdown beginning after server drain");
    } else {
        info!("Background task shutdown beginning after server shutdown did not complete cleanly");
    }
    let _ = shutdown_tx.send(true);
    if let Some(handle) = cleanup_handle {
        match tokio::time::timeout(Duration::from_secs(10), handle).await {
            Ok(Ok(())) => info!("Refresh token cleanup task stopped"),
            Ok(Err(err)) => warn!(%err, "Refresh token cleanup task join failed"),
            Err(_) => warn!("Refresh token cleanup task did not stop within shutdown timeout"),
        }
    } else {
        info!("Refresh token cleanup task not running");
    }
    info!("Background task shutdown complete; shutdown sequence finished");
}

async fn shutdown_signal() -> &'static str {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => "ctrl_c",
        _ = terminate => "sigterm",
    }
}
