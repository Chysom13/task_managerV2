use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use axum::{extract::Request, middleware::Next, response::Response};

use crate::shared::state::AppState;

struct ActiveRequestGuard(Arc<AtomicUsize>);

impl Drop for ActiveRequestGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

pub async fn track_active_requests(
    axum::extract::State(state): axum::extract::State<Arc<AppState>>,
    req: Request,
    next: Next,
) -> Response {
    state.active_requests.fetch_add(1, Ordering::Relaxed);
    let _guard = ActiveRequestGuard(Arc::clone(&state.active_requests));
    next.run(req).await
}
