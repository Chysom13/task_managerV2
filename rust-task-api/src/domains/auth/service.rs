use argon2::{Argon2, PasswordVerifier, password_hash::PasswordHasher};
use chrono::{Duration, Utc};
use jsonwebtoken::{EncodingKey, Header, encode};
use rand::{TryRng, rngs::SysRng};
use serde::Serialize;
use sha2::{Digest, Sha256};
use tracing::{error, warn};
use uuid::Uuid;

use crate::{
    config::auth::AuthConfig,
    domains::auth::{
        models::{
            AccessTokenResponse, AuthResponse, LoginUser, RegisterUser, UpdateProfile,
            UserProfileResponse, UserResponse,
        },
        repository::UserRepository,
    },
    shared::errors::ApiError,
};

#[derive(Debug, Serialize)]
struct Claims {
    sub: String,
    exp: usize,
}

pub struct AuthTokens {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: u64,
    pub refresh_token: String,
}

pub struct AuthSession {
    pub user: UserResponse,
    pub tokens: AuthTokens,
}

pub struct RefreshedSession {
    pub access: AccessTokenResponse,
    pub refresh_token: String,
}

fn normalize_username(raw_username: &str) -> Result<String, ApiError> {
    let username = raw_username.to_lowercase();
    let length = username.chars().count();

    if !(3..=30).contains(&length) {
        return Err(ApiError::BadRequest(
            "Username must be between 3 and 30 characters".to_string(),
        ));
    }

    if !username
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return Err(ApiError::BadRequest(
            "Username may only contain lowercase letters, numbers, and underscores".to_string(),
        ));
    }

    Ok(username)
}

fn map_registration_unique_violation(error: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db_error) = &error
        && db_error.code().as_deref() == Some("23505")
    {
        if db_error.constraint() == Some("users_username_lower_unique") {
            return ApiError::Conflict("Username is already taken".to_string());
        }

        return ApiError::Conflict("An account with this email already exists".to_string());
    }

    ApiError::InternalServerError
}

fn generate_refresh_token() -> Result<String, ApiError> {
    let mut bytes = [0u8; 32];
    SysRng.try_fill_bytes(&mut bytes).map_err(|error| {
        error!(%error, "Failed to generate refresh token");
        ApiError::InternalServerError
    })?;

    Ok(hex::encode(bytes))
}

fn hash_refresh_token(token: &str) -> Vec<u8> {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hasher.finalize().to_vec()
}

async fn hash_password(password: String) -> Result<String, ApiError> {
    tokio::task::spawn_blocking(move || {
        Argon2::default()
            .hash_password(password.as_bytes())
            .map(|hash| hash.to_string())
    })
    .await
    .map_err(|error| {
        error!(%error, "Password hashing task failed");
        ApiError::InternalServerError
    })?
    .map_err(|error| {
        error!(%error, "Failed to hash password");
        ApiError::InternalServerError
    })
}

async fn verify_password(password: String, password_hash: String) -> Result<(), ApiError> {
    tokio::task::spawn_blocking(move || {
        let parsed_hash = argon2::PasswordHash::new(&password_hash)?;
        Argon2::default().verify_password(password.as_bytes(), &parsed_hash)
    })
    .await
    .map_err(|error| {
        error!(%error, "Password verification task failed");
        ApiError::InternalServerError
    })?
    .map_err(|_| ApiError::Unauthorized("Invalid email or password".to_string()))
}

fn create_access_token(user_id: i32, config: &AuthConfig) -> Result<AuthTokens, ApiError> {
    let expires_in = config.access_token_ttl_seconds();
    let expiration =
        (Utc::now() + Duration::minutes(config.access_token_expiry_minutes)).timestamp() as usize;

    let claims = Claims {
        sub: user_id.to_string(),
        exp: expiration,
    };

    let encoding_key = EncodingKey::from_secret(config.jwt_secret.as_bytes()).map_err(|error| {
        error!(%error, "Failed to create JWT encoding key");
        ApiError::InternalServerError
    })?;

    let header = Header::new(config.jwt_algorithm);
    let token = encode(&header, &claims, &encoding_key).map_err(|error| {
        error!(%error, "Failed to encode access token");
        ApiError::InternalServerError
    })?;

    Ok(AuthTokens {
        access_token: token,
        token_type: "Bearer".to_string(),
        expires_in,
        refresh_token: String::new(),
    })
}

fn create_refresh_expiry(config: &AuthConfig) -> chrono::DateTime<Utc> {
    Utc::now() + Duration::days(config.refresh_token_expiry_days)
}

pub async fn register_user_service(
    repository: &UserRepository,
    config: &AuthConfig,
    payload: RegisterUser,
) -> Result<AuthSession, ApiError> {
    let username = normalize_username(&payload.username)?;
    let email = payload.email.trim().to_lowercase();

    if email.len() > 255
        || !email.contains('@')
        || !email
            .split('@')
            .nth(1)
            .is_some_and(|domain| domain.contains('.'))
    {
        return Err(ApiError::BadRequest(
            "Please provide a valid email address".to_string(),
        ));
    }

    let password_length = payload.password.chars().count();
    if !(8..=128).contains(&password_length) {
        return Err(ApiError::BadRequest(
            "Password must be between 8 and 128 characters".to_string(),
        ));
    }

    let username_taken = repository
        .username_exists(&username, None)
        .await
        .map_err(|error| {
            error!(%error, "Failed to check username availability");
            ApiError::InternalServerError
        })?;

    if username_taken {
        return Err(ApiError::Conflict("Username is already taken".to_string()));
    }

    // Hash on a blocking thread to avoid stalling the async runtime.
    let password_hash = hash_password(payload.password).await?;

    let refresh_token = generate_refresh_token()?;
    let refresh_hash = hash_refresh_token(&refresh_token);
    let family_id = Uuid::new_v4();
    let refresh_expires_at = create_refresh_expiry(config);

    let mut tx = repository.begin_tx().await.map_err(|error| {
        error!(%error, "Failed to begin registration transaction");
        ApiError::InternalServerError
    })?;

    let user = UserRepository::create_user_tx(&mut tx, &username, &email, &password_hash)
        .await
        .map_err(|error| {
            // If the insert failed due to a race on unique constraints, preserve
            // the existing conflict response. The transaction is rolled back on drop.
            map_registration_unique_violation(error)
        })?;

    UserRepository::insert_refresh_token_tx(
        &mut tx,
        user.id,
        &refresh_hash,
        family_id,
        refresh_expires_at,
    )
    .await
    .map_err(|error| {
        error!(%error, user_id = user.id, "Failed to persist initial refresh token during registration");
        ApiError::InternalServerError
    })?;

    tx.commit().await.map_err(|error| {
        error!(%error, user_id = user.id, "Failed to commit registration transaction");
        ApiError::InternalServerError
    })?;

    let mut tokens = create_access_token(user.id, config)?;
    tokens.refresh_token = refresh_token;

    Ok(AuthSession {
        user: UserResponse {
            id: user.id,
            username: user.username,
            email: user.email,
        },
        tokens,
    })
}

pub async fn login_user_service(
    repository: &UserRepository,
    config: &AuthConfig,
    payload: LoginUser,
) -> Result<AuthSession, ApiError> {
    let email = payload.email.trim().to_lowercase();

    let user = repository
        .find_by_email(&email)
        .await
        .map_err(|error| {
            error!(%error, "Failed to look up user by email");
            ApiError::InternalServerError
        })?
        .ok_or_else(|| ApiError::Unauthorized("Invalid email or password".to_string()))?;

    // Verify on a blocking thread to avoid stalling the async runtime.
    verify_password(payload.password, user.password_hash.clone()).await?;

    let mut tokens = create_access_token(user.id, config)?;
    let refresh_token = generate_refresh_token()?;
    let refresh_hash = hash_refresh_token(&refresh_token);
    let family_id = Uuid::new_v4();

    repository
        .create_refresh_token(
            user.id,
            &refresh_hash,
            family_id,
            create_refresh_expiry(config),
        )
        .await
        .map_err(|error| {
            error!(%error, user_id = user.id, "Failed to persist refresh token");
            ApiError::InternalServerError
        })?;

    tokens.refresh_token = refresh_token;

    Ok(AuthSession {
        user: UserResponse {
            id: user.id,
            username: user.username,
            email: user.email,
        },
        tokens,
    })
}

pub async fn refresh_session_service(
    repository: &UserRepository,
    config: &AuthConfig,
    refresh_token: &str,
) -> Result<RefreshedSession, ApiError> {
    let token_hash = hash_refresh_token(refresh_token);
    let mut tx = repository.begin_tx().await.map_err(|error| {
        error!(%error, "Failed to begin refresh transaction");
        ApiError::InternalServerError
    })?;

    let record = UserRepository::find_refresh_token_for_update(&mut tx, &token_hash)
        .await
        .map_err(|error| {
            error!(%error, "Failed to look up refresh token");
            ApiError::InternalServerError
        })?
        .ok_or_else(|| ApiError::Unauthorized("Invalid refresh token".to_string()))?;

    let now = Utc::now();
    if record.expires_at <= now {
        let _ = UserRepository::revoke_refresh_family_tx(&mut tx, record.family_id).await;
        tx.commit().await.map_err(|error| {
            error!(%error, "Failed to commit expired refresh handling");
            ApiError::InternalServerError
        })?;
        return Err(ApiError::Unauthorized("Refresh token expired".to_string()));
    }

    if record.revoked_at.is_some() || record.replaced_by.is_some() {
        warn!(family_id = %record.family_id, "Refresh token reuse detected");
        let _ = UserRepository::revoke_refresh_family_tx(&mut tx, record.family_id).await;
        tx.commit().await.map_err(|error| {
            error!(%error, "Failed to commit refresh reuse handling");
            ApiError::InternalServerError
        })?;
        return Err(ApiError::Unauthorized("Invalid refresh token".to_string()));
    }

    let user_exists = repository
        .user_exists(record.user_id)
        .await
        .map_err(|error| {
            error!(%error, user_id = record.user_id, "Failed to verify refresh token user");
            ApiError::InternalServerError
        })?;
    if !user_exists {
        let _ = UserRepository::revoke_refresh_family_tx(&mut tx, record.family_id).await;
        tx.commit().await.map_err(|error| {
            error!(%error, "Failed to commit refresh handling for missing user");
            ApiError::InternalServerError
        })?;
        return Err(ApiError::Unauthorized("Invalid refresh token".to_string()));
    }

    let replacement_token = generate_refresh_token()?;
    let replacement_hash = hash_refresh_token(&replacement_token);
    let replacement_id = UserRepository::insert_refresh_token_tx(
        &mut tx,
        record.user_id,
        &replacement_hash,
        record.family_id,
        create_refresh_expiry(config),
    )
    .await
    .map_err(|error| {
        error!(%error, "Failed to insert replacement refresh token");
        ApiError::InternalServerError
    })?;

    let rotated = UserRepository::rotate_refresh_token_tx(&mut tx, record.id, replacement_id)
        .await
        .map_err(|error| {
            error!(%error, "Failed to rotate refresh token");
            ApiError::InternalServerError
        })?;

    if !rotated {
        let _ = UserRepository::revoke_refresh_family_tx(&mut tx, record.family_id).await;
        tx.commit().await.map_err(|error| {
            error!(%error, "Failed to commit concurrent refresh handling");
            ApiError::InternalServerError
        })?;
        return Err(ApiError::Unauthorized("Invalid refresh token".to_string()));
    }

    let tokens = create_access_token(record.user_id, config)?;
    tx.commit().await.map_err(|error| {
        error!(%error, "Failed to commit refresh rotation");
        ApiError::InternalServerError
    })?;

    Ok(RefreshedSession {
        access: AccessTokenResponse {
            access_token: tokens.access_token,
            token_type: tokens.token_type,
        },
        refresh_token: replacement_token,
    })
}

pub async fn logout_service(
    repository: &UserRepository,
    refresh_token: Option<&str>,
) -> Result<(), ApiError> {
    let Some(refresh_token) = refresh_token else {
        return Ok(());
    };

    let hash = hash_refresh_token(refresh_token);
    repository
        .revoke_refresh_family_by_hash(&hash)
        .await
        .map_err(|error| {
            error!(%error, "Failed to revoke refresh token family on logout");
            ApiError::InternalServerError
        })?;

    Ok(())
}

pub async fn logout_all_service(repository: &UserRepository, user_id: i32) -> Result<(), ApiError> {
    repository
        .revoke_all_user_refresh_tokens(user_id)
        .await
        .map_err(|error| {
            error!(%error, user_id, "Failed to revoke all refresh tokens");
            ApiError::InternalServerError
        })?;
    Ok(())
}

pub async fn get_current_user_service(
    repository: &UserRepository,
    user_id: i32,
) -> Result<UserProfileResponse, ApiError> {
    repository
        .find_by_id(user_id)
        .await
        .map_err(|error| {
            error!(%error, user_id, "Failed to fetch current user");
            ApiError::InternalServerError
        })?
        .ok_or(ApiError::Unauthorized(
            "User account no longer exists".to_string(),
        ))
}

pub async fn update_profile_service(
    repository: &UserRepository,
    user_id: i32,
    payload: UpdateProfile,
) -> Result<UserProfileResponse, ApiError> {
    let username = normalize_username(&payload.username)?;

    let username_taken = repository
        .username_exists(&username, Some(user_id))
        .await
        .map_err(|error| {
            error!(%error, "Failed to check username availability");
            ApiError::InternalServerError
        })?;

    if username_taken {
        return Err(ApiError::Conflict("Username is already taken".to_string()));
    }

    let profile = repository
        .update_username(user_id, &username)
        .await
        .map_err(|error| {
            if let sqlx::Error::Database(db_error) = &error
                && db_error.code().as_deref() == Some("23505")
            {
                return ApiError::Conflict("Username is already taken".to_string());
            }

            error!(%error, "Failed to update username");
            ApiError::InternalServerError
        })?;

    profile.ok_or_else(|| ApiError::Unauthorized("User account no longer exists".to_string()))
}

pub fn auth_response_from_session(session: AuthSession) -> AuthResponse {
    AuthResponse {
        access_token: session.tokens.access_token,
        token_type: session.tokens.token_type,
        expires_in: session.tokens.expires_in,
        user: session.user,
    }
}
