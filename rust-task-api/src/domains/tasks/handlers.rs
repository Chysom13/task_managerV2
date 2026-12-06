use axum::{Extension, Json, extract::State, http::StatusCode};
use std::sync::Arc;

use crate::{
    domains::tasks::{
        models::{CreateTask, PaginatedTasks, PatchTask, Task, TaskQuery, TaskStats, UpdateTask},
        service,
    },
    middleware::auth::AuthenticatedUser,
    shared::{
        errors::ApiError,
        extractors::{AppJson, AppPath, AppQuery},
        state::AppState,
    },
};

pub async fn get_tasks_handler(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<AuthenticatedUser>,
    AppQuery(params): AppQuery<TaskQuery>,
) -> Result<Json<PaginatedTasks>, ApiError> {
    let tasks = service::get_tasks_services(&state.repository, user.user_id, params).await?;

    Ok(Json(tasks))
}

pub async fn create_task_handler(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<AuthenticatedUser>,
    AppJson(payload): AppJson<CreateTask>,
) -> Result<(StatusCode, Json<Task>), ApiError> {
    let task = service::create_task_services(&state.repository, user.user_id, payload).await?;

    Ok((StatusCode::CREATED, Json(task)))
}

pub async fn update_task_handler(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<AuthenticatedUser>,
    AppPath(id): AppPath<u32>,
    AppJson(payload): AppJson<UpdateTask>,
) -> Result<Json<Task>, ApiError> {
    let task = service::update_task_services(&state.repository, user.user_id, id, payload).await?;

    Ok(Json(task))
}

pub async fn delete_task_handler(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<AuthenticatedUser>,
    AppPath(id): AppPath<u32>,
) -> Result<StatusCode, ApiError> {
    service::delete_task_services(&state.repository, user.user_id, id).await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn patch_task_handler(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<AuthenticatedUser>,
    AppPath(id): AppPath<u32>,
    AppJson(payload): AppJson<PatchTask>,
) -> Result<Json<Task>, ApiError> {
    let task = service::patch_task_services(&state.repository, user.user_id, id, payload).await?;

    Ok(Json(task))
}

pub async fn get_task_stats_handler(
    State(state): State<Arc<AppState>>,
    Extension(user): Extension<AuthenticatedUser>,
) -> Result<Json<TaskStats>, ApiError> {
    let stats = service::get_task_stats_services(&state.repository, user.user_id).await?;

    Ok(Json(stats))
}
