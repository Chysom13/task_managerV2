use std::time::Duration;

use tokio::sync::watch;
use tracing::{error, info};

use crate::domains::auth::repository::UserRepository;

#[derive(Debug, Clone, Copy)]
pub struct RefreshTokenCleanupConfig {
    pub enabled: bool,
    pub interval_secs: u64,
    pub retention_days: i64,
    pub batch_size: i64,
}

pub fn spawn_refresh_token_cleanup(
    repository: UserRepository,
    config: RefreshTokenCleanupConfig,
    mut shutdown: watch::Receiver<bool>,
) -> Option<tokio::task::JoinHandle<()>> {
    if !config.enabled {
        info!("Refresh token cleanup task disabled");
        return None;
    }

    Some(tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(config.interval_secs));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);

        info!(
            interval_secs = config.interval_secs,
            retention_days = config.retention_days,
            batch_size = config.batch_size,
            "Refresh token cleanup task started"
        );

        loop {
            tokio::select! {
                _ = interval.tick() => {
                    run_cleanup_cycle(&repository, config).await;
                }
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        info!("Refresh token cleanup task shutting down");
                        break;
                    }
                }
            }
        }
    }))
}

async fn run_cleanup_cycle(repository: &UserRepository, config: RefreshTokenCleanupConfig) {
    let mut total_deleted: u64 = 0;
    loop {
        match repository
            .cleanup_refresh_tokens(config.retention_days, config.batch_size)
            .await
        {
            Ok(deleted) => {
                total_deleted += deleted;
                if deleted < config.batch_size as u64 {
                    break;
                }
                // yield between batches to reduce sustained DB pressure
                tokio::task::yield_now().await;
            }
            Err(error) => {
                error!(
                    %error,
                    retention_days = config.retention_days,
                    batch_size = config.batch_size,
                    total_deleted,
                    "Refresh token cleanup failed"
                );
                return;
            }
        }
    }

    if total_deleted > 0 {
        info!(
            total_deleted,
            "Refresh token cleanup deleted expired/revoked records"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::watch;

    #[tokio::test]
    async fn cleanup_task_stops_on_shutdown_signal() {
        let db_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
            "postgres://postgres@localhost:5432/rust_task_manager_test".to_string()
        });
        let pool = sqlx::PgPool::connect(&db_url)
            .await
            .expect("connect test db");
        let repo = UserRepository::new(pool);
        let (tx, rx) = watch::channel(false);
        let handle = spawn_refresh_token_cleanup(
            repo,
            RefreshTokenCleanupConfig {
                enabled: true,
                interval_secs: 3600,
                retention_days: 30,
                batch_size: 100,
            },
            rx,
        )
        .expect("enabled");
        tx.send(true).expect("send shutdown");
        tokio::time::timeout(Duration::from_secs(2), handle)
            .await
            .expect("task should stop")
            .expect("join");
    }
}
