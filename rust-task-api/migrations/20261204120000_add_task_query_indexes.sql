-- Supports the default task list query: WHERE user_id = $1 ORDER BY id ASC/DESC LIMIT/OFFSET.
CREATE INDEX IF NOT EXISTS idx_tasks_user_id_id
    ON tasks (user_id, id);

-- Supports filtered lists by completion status (common UI filter) with stable id ordering.
CREATE INDEX IF NOT EXISTS idx_tasks_user_id_completed_id
    ON tasks (user_id, completed, id);

-- Supports filtered lists by priority with stable id ordering.
CREATE INDEX IF NOT EXISTS idx_tasks_user_id_priority_id
    ON tasks (user_id, priority, id);
