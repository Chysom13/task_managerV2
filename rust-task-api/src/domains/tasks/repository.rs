use sqlx::{FromRow, PgPool, Postgres, QueryBuilder};
use tracing::{info, instrument};

use super::models::{PatchTask, Priority, Task, TaskStats};

// Represents a row retrieved from PostgreSQL.
#[derive(Debug, FromRow)]
struct TaskRow {
    id: i32,
    title: String,
    priority: String,
    completed: bool,
}

// Represents a paginated task row. The total is repeated per row when using
// COUNT(*) OVER(); callers read it from the first row. For empty result sets
// (including out-of-range pages) we fall back to a COUNT query to preserve the
// total_items contract.
#[derive(Debug, FromRow)]
struct TaskListRow {
    id: i32,
    title: String,
    priority: String,
    completed: bool,
    total_items: i64,
}

// Converts the database representation into our application model.
impl TryFrom<TaskRow> for Task {
    type Error = sqlx::Error;

    fn try_from(row: TaskRow) -> Result<Self, Self::Error> {
        let priority = match row.priority.as_str() {
            "low" => Priority::Low,
            "medium" => Priority::Medium,
            "high" => Priority::High,
            value => {
                return Err(sqlx::Error::Decode(
                    format!("Invalid task priority: {value}").into(),
                ));
            }
        };

        Ok(Task {
            id: row.id as u32,
            title: row.title,
            priority,
            completed: row.completed,
        })
    }
}

impl TryFrom<TaskListRow> for Task {
    type Error = sqlx::Error;

    fn try_from(row: TaskListRow) -> Result<Self, Self::Error> {
        Task::try_from(TaskRow {
            id: row.id,
            title: row.title,
            priority: row.priority,
            completed: row.completed,
        })
    }
}

#[derive(Clone)]
pub struct TaskRepository {
    pool: PgPool,
}

impl TaskRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    // Create a task belonging to a specific user.
    #[instrument(skip(self, title, priority))]
    pub async fn create(
        &self,
        user_id: i32,
        title: String,
        priority: Priority,
    ) -> Result<Task, sqlx::Error> {
        info!("Inserting new task into database");

        let row = sqlx::query_as::<_, TaskRow>(
            r#"
            INSERT INTO tasks (user_id, title, priority)
            VALUES ($1, $2, $3)
            RETURNING id, title, priority, completed
            "#,
        )
        .bind(user_id)
        .bind(title)
        .bind(priority.to_string())
        .fetch_one(&self.pool)
        .await?;

        let task = Task::try_from(row)?;

        info!(task_id = task.id, "Task inserted successfully");

        Ok(task)
    }

    // Update only a task owned by this user.
    #[instrument(skip(self, title, priority), fields(task_id = id, user_id))]
    pub async fn update(
        &self,
        user_id: i32,
        id: u32,
        title: String,
        priority: Priority,
        completed: bool,
    ) -> Result<Option<Task>, sqlx::Error> {
        let row = sqlx::query_as::<_, TaskRow>(
            r#"
            UPDATE tasks
            SET title = $1,
                priority = $2,
                completed = $3
            WHERE id = $4 AND user_id = $5
            RETURNING id, title, priority, completed
            "#,
        )
        .bind(title)
        .bind(priority.to_string())
        .bind(completed)
        .bind(id as i32)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        row.map(Task::try_from).transpose()
    }

    // Delete only a task owned by this user.
    #[instrument(skip(self), fields(task_id = id, user_id))]
    pub async fn delete(&self, user_id: i32, id: u32) -> Result<bool, sqlx::Error> {
        let result = sqlx::query("DELETE FROM tasks WHERE id = $1 AND user_id = $2")
            .bind(id as i32)
            .bind(user_id)
            .execute(&self.pool)
            .await?;

        let deleted = result.rows_affected() > 0;

        info!(
            deleted,
            rows_affected = result.rows_affected(),
            "Delete operation completed"
        );

        Ok(deleted)
    }

    // Patch only a task owned by this user.
    #[instrument(skip(self, payload), fields(task_id = id, user_id))]
    pub async fn patch(
        &self,
        user_id: i32,
        id: u32,
        payload: PatchTask,
    ) -> Result<Option<Task>, sqlx::Error> {
        let row = sqlx::query_as::<_, TaskRow>(
            r#"
            UPDATE tasks
            SET title = COALESCE($1, title),
                priority = COALESCE($2, priority),
                completed = COALESCE($3, completed)
            WHERE id = $4 AND user_id = $5
            RETURNING id, title, priority, completed
            "#,
        )
        .bind(payload.title)
        .bind(payload.priority.map(|p| p.to_string()))
        .bind(payload.completed)
        .bind(id as i32)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await?;

        row.map(Task::try_from).transpose()
    }

    // Retrieve filtered and paginated tasks belonging to one user.
    #[instrument(skip(self, priority))]
    #[allow(clippy::too_many_arguments)]
    pub async fn get_filtered(
        &self,
        user_id: i32,
        search: Option<&str>,
        completed: Option<bool>,
        priority: Option<String>,
        limit: i64,
        offset: i64,
        sort_by: &str,
        sort_order: &str,
    ) -> Result<(Vec<Task>, i64), sqlx::Error> {
        let search = search.map(str::trim).filter(|value| !value.is_empty());
        let search_pattern = search.map(|value| format!("%{}%", value));
        let priority = priority.as_deref();

        // Build the task retrieval query. COUNT(*) OVER() returns the total
        // matching rows without a second round trip for the common non-empty case.
        let mut query_builder = QueryBuilder::<Postgres>::new(
            "SELECT id, title, priority, completed, COUNT(*) OVER() AS total_items FROM tasks WHERE user_id = ",
        );
        query_builder.push_bind(user_id);

        if let Some(pattern) = search_pattern.as_deref() {
            query_builder.push(" AND title ILIKE ").push_bind(pattern);
        }
        if let Some(completed) = completed {
            query_builder.push(" AND completed = ").push_bind(completed);
        }
        if let Some(priority) = priority {
            query_builder.push(" AND priority = ").push_bind(priority);
        }

        // Sorting (values are validated by service layer).
        query_builder.push(" ORDER BY ");
        match sort_by {
            "title" => query_builder.push("title"),
            "priority" => query_builder.push("priority"),
            "completed" => query_builder.push("completed"),
            _ => query_builder.push("id"),
        };
        match sort_order {
            "DESC" => query_builder.push(" DESC"),
            _ => query_builder.push(" ASC"),
        };
        if sort_by != "id" {
            query_builder.push(", id ASC");
        }

        // Pagination.
        query_builder
            .push(" LIMIT ")
            .push_bind(limit)
            .push(" OFFSET ")
            .push_bind(offset);

        let rows = query_builder
            .build_query_as::<TaskListRow>()
            .fetch_all(&self.pool)
            .await?;

        if rows.is_empty() {
            // Preserve correct total_items for out-of-range/empty pages.
            let mut count_builder =
                QueryBuilder::<Postgres>::new("SELECT COUNT(*) FROM tasks WHERE user_id = ");
            count_builder.push_bind(user_id);
            if let Some(pattern) = search_pattern.as_deref() {
                count_builder.push(" AND title ILIKE ").push_bind(pattern);
            }
            if let Some(completed) = completed {
                count_builder.push(" AND completed = ").push_bind(completed);
            }
            if let Some(priority) = priority {
                count_builder.push(" AND priority = ").push_bind(priority);
            }
            let total_items = count_builder
                .build_query_scalar::<i64>()
                .fetch_one(&self.pool)
                .await?;
            return Ok((Vec::new(), total_items));
        }

        let total_items = rows.first().map(|row| row.total_items).unwrap_or(0);
        let tasks = rows
            .into_iter()
            .map(Task::try_from)
            .collect::<Result<Vec<Task>, sqlx::Error>>()?;

        Ok((tasks, total_items))
    }

    // Retrieve aggregate task statistics for a specific user.
    #[instrument(skip(self), fields(user_id))]
    pub async fn get_stats(&self, user_id: i32) -> Result<TaskStats, sqlx::Error> {
        let stats = sqlx::query_as::<_, TaskStats>(
            r#"
        SELECT
            COUNT(*) AS total_tasks,
            COUNT(*) FILTER (WHERE completed = TRUE) AS completed_tasks,
            COUNT(*) FILTER (WHERE completed = FALSE) AS pending_tasks,
            COUNT(*) FILTER (WHERE priority = 'high') AS high_priority_tasks
        FROM tasks
        WHERE user_id = $1
        "#,
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await?;

        Ok(stats)
    }
}
