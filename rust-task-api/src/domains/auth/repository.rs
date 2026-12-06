use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use super::models::{RefreshTokenRecord, User, UserProfileResponse};

#[derive(Clone)]
pub struct UserRepository {
    pool: PgPool,
}

impl UserRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    pub async fn create_user(
        &self,
        username: &str,
        email: &str,
        password_hash: &str,
    ) -> Result<User, sqlx::Error> {
        let mut tx = self.pool.begin().await?;
        let user = Self::create_user_tx(&mut tx, username, email, password_hash).await?;
        tx.commit().await?;
        Ok(user)
    }

    pub async fn create_user_tx(
        tx: &mut Transaction<'_, Postgres>,
        username: &str,
        email: &str,
        password_hash: &str,
    ) -> Result<User, sqlx::Error> {
        let user = sqlx::query_as::<_, User>(
            r#"
            INSERT INTO users (username, email, password_hash)
            VALUES ($1, $2, $3)
            RETURNING id, username, email, password_hash
            "#,
        )
        .bind(username)
        .bind(email)
        .bind(password_hash)
        .fetch_one(&mut **tx)
        .await?;

        Ok(user)
    }

    pub async fn find_by_email(&self, email: &str) -> Result<Option<User>, sqlx::Error> {
        let user = sqlx::query_as::<_, User>(
            r#"
        SELECT id, username, email, password_hash
        FROM users
        WHERE email = $1
        "#,
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await?;

        Ok(user)
    }

    pub async fn find_by_id(
        &self,
        user_id: i32,
    ) -> Result<Option<UserProfileResponse>, sqlx::Error> {
        sqlx::query_as::<_, UserProfileResponse>(
            r#"
        SELECT id, username, email, created_at
        FROM users
        WHERE id = $1
        "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
    }

    // Case-insensitive availability check. An excluded user id lets profile
    // updates keep their current username without conflicting with themselves.
    pub async fn username_exists(
        &self,
        username: &str,
        exclude_user_id: Option<i32>,
    ) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar::<_, bool>(
            r#"
        SELECT EXISTS (
            SELECT 1
            FROM users
            WHERE lower(username) = lower($1)
              AND ($2::int IS NULL OR id <> $2)
        )
        "#,
        )
        .bind(username)
        .bind(exclude_user_id)
        .fetch_one(&self.pool)
        .await
    }

    pub async fn update_username(
        &self,
        user_id: i32,
        username: &str,
    ) -> Result<Option<UserProfileResponse>, sqlx::Error> {
        sqlx::query_as::<_, UserProfileResponse>(
            r#"
        UPDATE users
        SET username = $1
        WHERE id = $2
        RETURNING id, username, email, created_at
        "#,
        )
        .bind(username)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
    }

    pub async fn user_exists(&self, user_id: i32) -> Result<bool, sqlx::Error> {
        sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM users WHERE id = $1)")
            .bind(user_id)
            .fetch_one(&self.pool)
            .await
    }

    pub async fn create_refresh_token(
        &self,
        user_id: i32,
        token_hash: &[u8],
        family_id: Uuid,
        expires_at: DateTime<Utc>,
    ) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar::<_, i64>(
            r#"
            INSERT INTO refresh_tokens (user_id, token_hash, family_id, expires_at)
            VALUES ($1, $2, $3, $4)
            RETURNING id
            "#,
        )
        .bind(user_id)
        .bind(token_hash)
        .bind(family_id)
        .bind(expires_at)
        .fetch_one(&self.pool)
        .await
    }

    pub async fn begin_tx(&self) -> Result<Transaction<'_, Postgres>, sqlx::Error> {
        self.pool.begin().await
    }

    pub async fn find_refresh_token_for_update(
        tx: &mut Transaction<'_, Postgres>,
        token_hash: &[u8],
    ) -> Result<Option<RefreshTokenRecord>, sqlx::Error> {
        sqlx::query_as::<_, RefreshTokenRecord>(
            r#"
            SELECT id, user_id, token_hash, family_id, expires_at, revoked_at, replaced_by
            FROM refresh_tokens
            WHERE token_hash = $1
            FOR UPDATE
            "#,
        )
        .bind(token_hash)
        .fetch_optional(&mut **tx)
        .await
    }

    pub async fn insert_refresh_token_tx(
        tx: &mut Transaction<'_, Postgres>,
        user_id: i32,
        token_hash: &[u8],
        family_id: Uuid,
        expires_at: DateTime<Utc>,
    ) -> Result<i64, sqlx::Error> {
        sqlx::query_scalar::<_, i64>(
            r#"
            INSERT INTO refresh_tokens (user_id, token_hash, family_id, expires_at)
            VALUES ($1, $2, $3, $4)
            RETURNING id
            "#,
        )
        .bind(user_id)
        .bind(token_hash)
        .bind(family_id)
        .bind(expires_at)
        .fetch_one(&mut **tx)
        .await
    }

    pub async fn rotate_refresh_token_tx(
        tx: &mut Transaction<'_, Postgres>,
        token_id: i64,
        replacement_id: i64,
    ) -> Result<bool, sqlx::Error> {
        let result = sqlx::query(
            r#"
            UPDATE refresh_tokens
            SET revoked_at = NOW(), replaced_by = $2
            WHERE id = $1 AND revoked_at IS NULL AND replaced_by IS NULL
            "#,
        )
        .bind(token_id)
        .bind(replacement_id)
        .execute(&mut **tx)
        .await?;

        Ok(result.rows_affected() == 1)
    }

    pub async fn revoke_refresh_family_tx(
        tx: &mut Transaction<'_, Postgres>,
        family_id: Uuid,
    ) -> Result<u64, sqlx::Error> {
        let result = sqlx::query(
            r#"
            UPDATE refresh_tokens
            SET revoked_at = NOW()
            WHERE family_id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(family_id)
        .execute(&mut **tx)
        .await?;

        Ok(result.rows_affected())
    }

    pub async fn revoke_refresh_family_by_hash(
        &self,
        token_hash: &[u8],
    ) -> Result<u64, sqlx::Error> {
        let mut tx = self.pool.begin().await?;
        let record = Self::find_refresh_token_for_update(&mut tx, token_hash).await?;
        let Some(record) = record else {
            tx.commit().await?;
            return Ok(0);
        };

        let affected = Self::revoke_refresh_family_tx(&mut tx, record.family_id).await?;
        tx.commit().await?;
        Ok(affected)
    }

    pub async fn revoke_all_user_refresh_tokens(&self, user_id: i32) -> Result<u64, sqlx::Error> {
        let result = sqlx::query(
            r#"
            UPDATE refresh_tokens
            SET revoked_at = NOW()
            WHERE user_id = $1 AND revoked_at IS NULL
            "#,
        )
        .bind(user_id)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected())
    }

    /// Deletes expired/revoked/replaced refresh tokens in bounded batches.
    ///
    /// Safety/retention:
    /// - Never deletes active tokens: `revoked_at IS NULL AND replaced_by IS NULL AND expires_at > NOW()`.
    /// - Only deletes rows whose `expires_at < NOW() - retention_interval` OR whose
    ///   `revoked_at < NOW() - retention_interval` (covers revoked/replaced rows).
    /// - Retention must be >= refresh token max lifetime to preserve replay-detection evidence
    ///   for delayed reuse attempts; config validation enforces this.
    /// - Batched via `LIMIT` subselect to avoid large transactions/locks.
    pub async fn cleanup_refresh_tokens(
        &self,
        retention_days: i64,
        batch_size: i64,
    ) -> Result<u64, sqlx::Error> {
        let result = sqlx::query(
            r#"
            WITH candidates AS (
                SELECT id
                FROM refresh_tokens
                WHERE
                    (
                        expires_at < NOW() - make_interval(days => $1::int)
                        OR revoked_at < NOW() - make_interval(days => $1::int)
                    )
                    AND NOT (
                        revoked_at IS NULL
                        AND replaced_by IS NULL
                        AND expires_at > NOW()
                    )
                ORDER BY COALESCE(revoked_at, expires_at), id
                LIMIT $2
            )
            DELETE FROM refresh_tokens rt
            USING candidates c
            WHERE rt.id = c.id
            "#,
        )
        .bind(retention_days)
        .bind(batch_size)
        .execute(&self.pool)
        .await?;

        Ok(result.rows_affected())
    }
}
