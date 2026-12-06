use std::time::Duration;

use sqlx::{
    ConnectOptions, PgPool,
    postgres::{PgConnectOptions, PgPoolOptions},
};
use tracing::{error, info};

pub async fn create_pool() -> Result<PgPool, sqlx::Error> {
    let database_url = std::env::var("DATABASE_URL")
        .map_err(|_| sqlx::Error::Configuration("DATABASE_URL must be set".into()))?;

    let max_connections = parse_u32_env("DB_MAX_CONNECTIONS", 5).map_err(|e| {
        sqlx::Error::Configuration(format!("Invalid DB_MAX_CONNECTIONS: {e}").into())
    })?;
    if max_connections == 0 {
        return Err(sqlx::Error::Configuration(
            "DB_MAX_CONNECTIONS must be greater than 0".into(),
        ));
    }

    let acquire_timeout_secs = parse_u64_env("DB_ACQUIRE_TIMEOUT_SECS", 5).map_err(|e| {
        sqlx::Error::Configuration(format!("Invalid DB_ACQUIRE_TIMEOUT_SECS: {e}").into())
    })?;
    if acquire_timeout_secs == 0 {
        return Err(sqlx::Error::Configuration(
            "DB_ACQUIRE_TIMEOUT_SECS must be greater than 0".into(),
        ));
    }

    info!(
        max_connections,
        acquire_timeout_secs, "Connecting to PostgreSQL database..."
    );

    let connect_options = database_url
        .parse::<PgConnectOptions>()?
        .log_statements(log::LevelFilter::Off)
        .log_slow_statements(log::LevelFilter::Warn, Duration::from_millis(500));

    let pool = PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(acquire_timeout_secs))
        .connect_with(connect_options)
        .await
        .map_err(|err| {
            error!(error = %err, "PostgreSQL connection failed");
            err
        })?;

    info!("Connected to PostgreSQL successfully");

    Ok(pool)
}

fn parse_u32_env(name: &str, default: u32) -> Result<u32, String> {
    match std::env::var(name) {
        Ok(v) => v
            .parse::<u32>()
            .map_err(|_| format!("{name} must be a valid unsigned integer")),
        Err(_) => Ok(default),
    }
}

fn parse_u64_env(name: &str, default: u64) -> Result<u64, String> {
    match std::env::var(name) {
        Ok(v) => v
            .parse::<u64>()
            .map_err(|_| format!("{name} must be a valid unsigned integer")),
        Err(_) => Ok(default),
    }
}

pub async fn ping_pool(pool: &PgPool) -> Result<(), sqlx::Error> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(pool)
        .await
        .map(|_| ())
        .map_err(|err| {
            error!(error = %err, "PostgreSQL readiness check failed");
            err
        })
}
