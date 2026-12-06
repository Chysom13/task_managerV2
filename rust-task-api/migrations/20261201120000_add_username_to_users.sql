-- Add a user-facing username, backfill existing accounts safely, and
-- enforce case-insensitive uniqueness.

ALTER TABLE users ADD COLUMN username VARCHAR(30);

-- Backfill usernames for existing accounts without deleting any users.
-- The base name comes from the email local part. A stable id-based suffix
-- keeps generated names unique even when local parts collide.
DO $$
DECLARE
    user_record RECORD;
    base_name TEXT;
    suffix TEXT;
    candidate TEXT;
    max_base_length INTEGER;
BEGIN
    FOR user_record IN SELECT id, email FROM users ORDER BY id LOOP
        base_name := lower(
            regexp_replace(
                split_part(user_record.email, '@', 1),
                '[^a-zA-Z0-9_]',
                '',
                'g'
            )
        );

        IF length(base_name) < 3 THEN
            base_name := 'user';
        END IF;

        suffix := '_' || user_record.id::text;
        max_base_length := 30 - length(suffix);

        IF max_base_length < 1 THEN
            candidate := substr('user_' || user_record.id::text, 1, 30);
        ELSE
            candidate := substr(base_name, 1, max_base_length) || suffix;
        END IF;

        -- Safety net: if the generated name is already taken, fall back to
        -- an id-based name, which is unique because ids are unique.
        IF EXISTS (
            SELECT 1 FROM users
            WHERE lower(username) = lower(candidate)
        ) THEN
            candidate := substr('user_' || user_record.id::text, 1, 30);
        END IF;

        UPDATE users SET username = candidate WHERE id = user_record.id;
    END LOOP;
END $$;

ALTER TABLE users ALTER COLUMN username SET NOT NULL;

-- Case-insensitive uniqueness for usernames.
CREATE UNIQUE INDEX users_username_lower_unique
    ON users (lower(username));

-- Keep stored usernames within the API's validation rules.
ALTER TABLE users
    ADD CONSTRAINT valid_username
    CHECK (username ~ '^[a-z0-9_]{3,30}$');
