use crate::{
    domains::tasks::{
        models::{
            CreateTask, PaginatedTasks, Pagination, PatchTask, SortField, SortOrder, Task,
            TaskQuery, TaskStats, UpdateTask,
        },
        repository::TaskRepository,
    },
    shared::errors::ApiError,
};

use tracing::{error, info, instrument, warn};

#[instrument(skip(repository, params), fields(user_id))]
pub async fn get_tasks_services(
    repository: &TaskRepository,
    user_id: i32,
    params: TaskQuery,
) -> Result<PaginatedTasks, ApiError> {
    let page = params.page.unwrap_or(1);
    let limit = params.limit.unwrap_or(10);

    if page == 0 {
        return Err(ApiError::BadRequest(
            "Page must be greater than 0".to_string(),
        ));
    }

    if limit == 0 || limit > 100 {
        return Err(ApiError::BadRequest(
            "Limit must be between 1 and 100".to_string(),
        ));
    }

    let offset = (page - 1)
        .checked_mul(limit)
        .ok_or_else(|| ApiError::BadRequest("Invalid pagination values".to_string()))?;

    let sort_by = match params.sort_by {
        Some(SortField::Id) => "id",
        Some(SortField::Title) => "title",
        Some(SortField::Priority) => "priority",
        Some(SortField::Completed) => "completed",
        None => "id",
    };

    let sort_order = match params.sort_order {
        Some(SortOrder::Asc) => "ASC",
        Some(SortOrder::Desc) => "DESC",
        None => "ASC",
    };

    if let Some(search) = &params.search
        && search.trim().len() > 100
    {
        return Err(ApiError::BadRequest(
            "Search query cannot exceed 100 characters".to_string(),
        ));
    }

    let (tasks, total_items) = repository
        .get_filtered(
            user_id,
            params.search.as_deref(),
            params.completed,
            params.priority.map(|priority| priority.to_string()),
            limit as i64,
            offset as i64,
            sort_by,
            sort_order,
        )
        .await
        .map_err(|error| {
            error!(%error, "Failed to retrieve filtered tasks");
            ApiError::InternalServerError
        })?;

    let total_pages = (total_items / limit as i64) + i64::from(total_items % limit as i64 != 0);

    Ok(PaginatedTasks {
        data: tasks,
        pagination: Pagination {
            current_page: page,
            per_page: limit,
            total_items,
            total_pages: total_pages as u32,
        },
    })
}

#[instrument(skip(repository, payload), fields(user_id))]
pub async fn create_task_services(
    repository: &TaskRepository,
    user_id: i32,
    payload: CreateTask,
) -> Result<Task, ApiError> {
    info!("Creating a new task");

    let title = validate_title(&payload.title)?;

    repository
        .create(user_id, title, payload.priority)
        .await
        .map_err(|error| {
            error!(%error, "Failed to create task");
            ApiError::InternalServerError
        })
}

#[instrument(skip(repository, payload), fields(task_id = id, user_id))]
pub async fn update_task_services(
    repository: &TaskRepository,
    user_id: i32,
    id: u32,
    payload: UpdateTask,
) -> Result<Task, ApiError> {
    info!("Updating task");

    let title = validate_title(&payload.title)?;

    let task = repository
        .update(user_id, id, title, payload.priority, payload.completed)
        .await
        .map_err(|error| {
            error!(%error, "Failed to update task");
            ApiError::InternalServerError
        })?;

    task.ok_or_else(|| {
        warn!("Task not found or does not belong to this user");
        ApiError::NotFound("Task not found".to_string())
    })
}

#[instrument(skip(repository), fields(task_id = id, user_id))]
pub async fn delete_task_services(
    repository: &TaskRepository,
    user_id: i32,
    id: u32,
) -> Result<(), ApiError> {
    info!("Deleting task");

    let deleted = repository.delete(user_id, id).await.map_err(|error| {
        error!(%error, "Failed to delete task");
        ApiError::InternalServerError
    })?;

    if deleted {
        info!("Task deleted successfully");
        Ok(())
    } else {
        warn!("Task not found or does not belong to this user");
        Err(ApiError::NotFound("Task not found".to_string()))
    }
}

#[instrument(skip(repository, payload), fields(task_id = id, user_id))]
pub async fn patch_task_services(
    repository: &TaskRepository,
    user_id: i32,
    id: u32,
    payload: PatchTask,
) -> Result<Task, ApiError> {
    let mut payload = PatchTask {
        title: payload.title.map(|title| title.trim().to_string()),
        priority: payload.priority,
        completed: payload.completed,
    };

    if let Some(title) = payload.title.as_mut() {
        *title = validate_title(title)?;
    }

    if payload.title.is_none() && payload.priority.is_none() && payload.completed.is_none() {
        return Err(ApiError::BadRequest(
            "At least one field must be provided for an update".to_string(),
        ));
    }

    let task = repository
        .patch(user_id, id, payload)
        .await
        .map_err(|error| {
            error!(%error, "Failed to patch task");
            ApiError::InternalServerError
        })?;

    task.ok_or_else(|| ApiError::NotFound("Task not found".to_string()))
}

fn validate_title(title: &str) -> Result<String, ApiError> {
    let title = title.trim();

    if title.is_empty() {
        return Err(ApiError::BadRequest(
            "Task title cannot be empty".to_string(),
        ));
    }

    if title.chars().count() > 255 {
        return Err(ApiError::BadRequest(
            "Task title cannot exceed 255 characters".to_string(),
        ));
    }

    Ok(title.to_string())
}

pub async fn get_task_stats_services(
    repository: &TaskRepository,
    user_id: i32,
) -> Result<TaskStats, ApiError> {
    repository.get_stats(user_id).await.map_err(|error| {
        tracing::error!("Failed to retrieve task statistics: {error}");
        ApiError::InternalServerError
    })
}
