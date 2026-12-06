use crate::{
    config::auth::AuthConfig,
    domains::{auth::repository::UserRepository, tasks::repository::TaskRepository},
    shared::rate_limit::RateLimiter,
};
use sqlx::PgPool;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub repository: TaskRepository,
    pub user_repository: UserRepository,
    pub auth_config: AuthConfig,
    pub rate_limiter: std::sync::Arc<RateLimiter>,
    pub active_requests: Arc<AtomicUsize>,
}

impl AppState {
    pub fn new(
        pool: PgPool,
        auth_config: AuthConfig,
        rate_limiter: std::sync::Arc<RateLimiter>,
    ) -> Self {
        Self {
            repository: TaskRepository::new(pool.clone()),
            user_repository: UserRepository::new(pool.clone()),
            pool,
            auth_config,
            rate_limiter,
            active_requests: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn active_request_count(&self) -> usize {
        self.active_requests.load(Ordering::Relaxed)
    }

    pub async fn database_ready(&self) -> bool {
        sqlx::query_scalar::<_, i32>("SELECT 1")
            .fetch_one(&self.pool)
            .await
            .is_ok()
    }
}
