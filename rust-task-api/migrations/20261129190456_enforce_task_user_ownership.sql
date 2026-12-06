-- Add migration script here
ALTER TABLE tasks
ALTER COLUMN user_id SET NOT NULL;