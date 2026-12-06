use std::env;
use std::str::FromStr;

use base64::Engine;
use jsonwebtoken::Algorithm;

use crate::shared::rate_limit::{RateLimitConfig, RateLimitRule};
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct AuthConfig {
    pub jwt_secret: String,
    pub jwt_algorithm: Algorithm,
    pub access_token_expiry_minutes: i64,
    pub refresh_token_expiry_days: i64,
    pub refresh_cookie_name: String,
    pub refresh_cookie_secure: bool,
    pub refresh_cookie_path: String,
    pub refresh_cookie_same_site: SameSiteSetting,
    pub frontend_origins: Vec<String>,
    pub rate_limit: RateLimitConfig,
    pub refresh_cleanup_enabled: bool,
    pub refresh_cleanup_interval_secs: u64,
    pub refresh_cleanup_retention_days: i64,
    pub refresh_cleanup_batch_size: i64,
}

#[derive(Debug, Clone, Copy)]
pub enum SameSiteSetting {
    Lax,
    Strict,
    None,
}

impl SameSiteSetting {}

impl AuthConfig {
    pub fn from_env() -> Result<Self, String> {
        let jwt_secret = env::var("JWT_SECRET").map_err(|_| {
            "JWT_SECRET must be configured with a strong, random secret".to_string()
        })?;
        validate_jwt_secret(&jwt_secret)?;

        let jwt_algorithm = parse_jwt_algorithm()?;

        let access_token_expiry_minutes = parse_i64_env("ACCESS_TOKEN_EXPIRY_MINUTES", 15)?;
        if !(1..=60).contains(&access_token_expiry_minutes) {
            return Err("ACCESS_TOKEN_EXPIRY_MINUTES must be between 1 and 60".to_string());
        }

        let refresh_token_expiry_days = parse_i64_env("REFRESH_TOKEN_EXPIRY_DAYS", 30)?;
        if !(1..=90).contains(&refresh_token_expiry_days) {
            return Err("REFRESH_TOKEN_EXPIRY_DAYS must be between 1 and 90".to_string());
        }

        let refresh_cookie_name =
            env::var("REFRESH_COOKIE_NAME").unwrap_or_else(|_| "refresh_token".to_string());
        if refresh_cookie_name.trim().is_empty() {
            return Err("REFRESH_COOKIE_NAME must not be empty".to_string());
        }

        let refresh_cookie_secure = parse_bool_env("REFRESH_COOKIE_SECURE", true)?;
        let refresh_cookie_path =
            env::var("REFRESH_COOKIE_PATH").unwrap_or_else(|_| "/auth".to_string());
        if !refresh_cookie_path.starts_with('/') {
            return Err("REFRESH_COOKIE_PATH must start with '/'".to_string());
        }

        let refresh_cookie_same_site = match env::var("REFRESH_COOKIE_SAMESITE")
            .unwrap_or_else(|_| "Lax".to_string())
            .to_ascii_lowercase()
            .as_str()
        {
            "lax" => SameSiteSetting::Lax,
            "strict" => SameSiteSetting::Strict,
            "none" => SameSiteSetting::None,
            _ => return Err("REFRESH_COOKIE_SAMESITE must be Lax, Strict, or None".to_string()),
        };

        if matches!(refresh_cookie_same_site, SameSiteSetting::None) && !refresh_cookie_secure {
            return Err(
                "REFRESH_COOKIE_SAMESITE=None requires REFRESH_COOKIE_SECURE=true".to_string(),
            );
        }

        let frontend_origins = env::var("FRONTEND_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:5173,http://127.0.0.1:5173".to_string())
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        if frontend_origins.is_empty() {
            return Err("FRONTEND_ORIGINS must contain at least one origin".to_string());
        }

        let trust_proxy_headers = parse_bool_env("TRUST_PROXY_HEADERS", false)?;

        let refresh_cleanup_enabled = parse_bool_env("REFRESH_TOKEN_CLEANUP_ENABLED", true)?;
        let refresh_cleanup_interval_secs =
            parse_u64_env("REFRESH_TOKEN_CLEANUP_INTERVAL_SECS", 3600)?;
        let refresh_cleanup_retention_days =
            parse_i64_env("REFRESH_TOKEN_CLEANUP_RETENTION_DAYS", 30)?;
        let refresh_cleanup_batch_size = parse_i64_env("REFRESH_TOKEN_CLEANUP_BATCH_SIZE", 500)?;
        if refresh_cleanup_interval_secs == 0 {
            return Err("REFRESH_TOKEN_CLEANUP_INTERVAL_SECS must be greater than 0".to_string());
        }
        if refresh_cleanup_retention_days < 0 {
            return Err("REFRESH_TOKEN_CLEANUP_RETENTION_DAYS must be 0 or greater".to_string());
        }
        // Preserve replay-detection evidence for delayed reuse attempts: revoked/replaced rows
        // must outlive the maximum refresh token lifetime.
        if refresh_cleanup_retention_days < refresh_token_expiry_days {
            return Err(
                "REFRESH_TOKEN_CLEANUP_RETENTION_DAYS must be >= REFRESH_TOKEN_EXPIRY_DAYS"
                    .to_string(),
            );
        }
        if !(1..=10_000).contains(&refresh_cleanup_batch_size) {
            return Err("REFRESH_TOKEN_CLEANUP_BATCH_SIZE must be between 1 and 10000".to_string());
        }

        let rate_limit = RateLimitConfig {
            trust_proxy_headers,
            register: RateLimitRule {
                max_requests: parse_u32_env("AUTH_REGISTER_RATE_LIMIT_MAX", 5)?,
                window: Duration::from_secs(parse_u64_env(
                    "AUTH_REGISTER_RATE_LIMIT_WINDOW_SECS",
                    60,
                )?),
            },
            login: RateLimitRule {
                max_requests: parse_u32_env("AUTH_LOGIN_RATE_LIMIT_MAX", 10)?,
                window: Duration::from_secs(parse_u64_env(
                    "AUTH_LOGIN_RATE_LIMIT_WINDOW_SECS",
                    60,
                )?),
            },
            login_failure: RateLimitRule {
                max_requests: parse_u32_env("AUTH_LOGIN_FAILURE_LIMIT_MAX", 5)?,
                window: Duration::from_secs(parse_u64_env(
                    "AUTH_LOGIN_FAILURE_LIMIT_WINDOW_SECS",
                    900,
                )?),
            },
            refresh: RateLimitRule {
                max_requests: parse_u32_env("AUTH_REFRESH_RATE_LIMIT_MAX", 30)?,
                window: Duration::from_secs(parse_u64_env(
                    "AUTH_REFRESH_RATE_LIMIT_WINDOW_SECS",
                    60,
                )?),
            },
            logout: RateLimitRule {
                max_requests: parse_u32_env("AUTH_LOGOUT_RATE_LIMIT_MAX", 20)?,
                window: Duration::from_secs(parse_u64_env(
                    "AUTH_LOGOUT_RATE_LIMIT_WINDOW_SECS",
                    60,
                )?),
            },
            logout_all: RateLimitRule {
                max_requests: parse_u32_env("AUTH_LOGOUT_ALL_RATE_LIMIT_MAX", 10)?,
                window: Duration::from_secs(parse_u64_env(
                    "AUTH_LOGOUT_ALL_RATE_LIMIT_WINDOW_SECS",
                    60,
                )?),
            },
        };

        for (name, rule) in [
            ("AUTH_REGISTER_RATE_LIMIT", &rate_limit.register),
            ("AUTH_LOGIN_RATE_LIMIT", &rate_limit.login),
            ("AUTH_LOGIN_FAILURE_LIMIT", &rate_limit.login_failure),
            ("AUTH_REFRESH_RATE_LIMIT", &rate_limit.refresh),
            ("AUTH_LOGOUT_RATE_LIMIT", &rate_limit.logout),
            ("AUTH_LOGOUT_ALL_RATE_LIMIT", &rate_limit.logout_all),
        ] {
            if rule.max_requests == 0 {
                return Err(format!("{name}_MAX must be greater than 0"));
            }
            if rule.window.as_secs() == 0 {
                return Err(format!("{name}_WINDOW_SECS must be greater than 0"));
            }
        }

        Ok(Self {
            jwt_secret,
            jwt_algorithm,
            access_token_expiry_minutes,
            refresh_token_expiry_days,
            refresh_cookie_name,
            refresh_cookie_secure,
            refresh_cookie_path,
            refresh_cookie_same_site,
            frontend_origins,
            rate_limit,
            refresh_cleanup_enabled,
            refresh_cleanup_interval_secs,
            refresh_cleanup_retention_days,
            refresh_cleanup_batch_size,
        })
    }

    pub fn access_token_ttl_seconds(&self) -> u64 {
        (self.access_token_expiry_minutes * 60) as u64
    }

    pub fn refresh_token_max_age_seconds(&self) -> i64 {
        self.refresh_token_expiry_days * 24 * 60 * 60
    }
}

fn parse_i64_env(name: &str, default: i64) -> Result<i64, String> {
    match env::var(name) {
        Ok(value) => value
            .parse::<i64>()
            .map_err(|_| format!("{name} must be a valid integer")),
        Err(_) => Ok(default),
    }
}

fn parse_bool_env(name: &str, default: bool) -> Result<bool, String> {
    match env::var(name) {
        Ok(value) => match value.to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Ok(true),
            "false" | "0" | "no" => Ok(false),
            _ => Err(format!("{name} must be true or false")),
        },
        Err(_) => Ok(default),
    }
}

fn parse_u32_env(name: &str, default: u32) -> Result<u32, String> {
    match env::var(name) {
        Ok(value) => value
            .parse::<u32>()
            .map_err(|_| format!("{name} must be a valid unsigned integer")),
        Err(_) => Ok(default),
    }
}

fn parse_u64_env(name: &str, default: u64) -> Result<u64, String> {
    match env::var(name) {
        Ok(value) => value
            .parse::<u64>()
            .map_err(|_| format!("{name} must be a valid unsigned integer")),
        Err(_) => Ok(default),
    }
}

fn validate_jwt_secret(secret: &str) -> Result<(), String> {
    if secret.trim().is_empty() {
        return Err("JWT_SECRET must be configured with a strong, random secret".to_string());
    }

    let trimmed = secret.trim();
    let lower = trimmed.to_ascii_lowercase();
    let obvious_placeholders = [
        "change-me",
        "changeme",
        "replace-me",
        "replace_with_a_strong_random_secret",
        "replace_with_a_strong",
        "your_jwt_secret",
        "your-secret-key",
        "jwt_secret",
    ];
    if obvious_placeholders.iter().any(|p| lower == *p)
        || lower.contains("replace_with")
        || lower.starts_with("your_secret")
        || lower.starts_with("your-secret")
        || lower.starts_with("<")
        || lower.ends_with(">")
    {
        return Err(
            "JWT_SECRET must be configured with a strong, random secret; placeholder values are not allowed"
                .to_string(),
        );
    }

    // Minimum accepted size: 32 bytes (256 bits) of secret material.
    // This is a baseline policy check, not proof of cryptographic entropy.
    // Accept raw secrets by byte length, or hex/base64/base64url encodings only when the
    // entire value decodes unambiguously.
    let decoded_len = decoded_secret_byte_len(trimmed)?;

    let byte_len = decoded_len.unwrap_or(trimmed.len());
    if byte_len < 32 {
        return Err(
            "JWT_SECRET is too weak; provide at least 256 bits (32 bytes) of random secret material"
                .to_string(),
        );
    }

    let unique_chars = trimmed
        .chars()
        .collect::<std::collections::HashSet<_>>()
        .len();
    if unique_chars < 10 {
        return Err(
            "JWT_SECRET is too weak; provide at least 256 bits (32 bytes) of random secret material"
                .to_string(),
        );
    }

    Ok(())
}

fn decoded_secret_byte_len(secret: &str) -> Result<Option<usize>, String> {
    let hex_candidate =
        secret.len().is_multiple_of(2) && secret.bytes().all(|b| b.is_ascii_hexdigit());
    let base64_candidate = secret
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'+' || b == b'/' || b == b'=');
    let base64url_candidate = secret
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'=');

    let mut decoded = None::<usize>;

    if hex_candidate && let Ok(bytes) = hex::decode(secret) {
        decoded = Some(bytes.len());
    }

    if base64_candidate && let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(secret)
    {
        if decoded.is_some_and(|len| len != bytes.len()) {
            return Err(
                "JWT_SECRET encoding is ambiguous; provide an unambiguous raw or encoded secret"
                    .to_string(),
            );
        }
        decoded = Some(bytes.len());
    }

    if base64url_candidate {
        let bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(secret)
            .or_else(|_| base64::engine::general_purpose::URL_SAFE.decode(secret));
        if let Ok(bytes) = bytes {
            if decoded.is_some_and(|len| len != bytes.len()) {
                return Err(
                    "JWT_SECRET encoding is ambiguous; provide an unambiguous raw or encoded secret"
                        .to_string(),
                );
            }
            decoded = Some(bytes.len());
        }
    }

    Ok(decoded)
}

fn parse_jwt_algorithm() -> Result<Algorithm, String> {
    let raw = env::var("JWT_ALGORITHM").unwrap_or_else(|_| "HS256".to_string());
    parse_jwt_algorithm_value(&raw)
}

fn parse_jwt_algorithm_value(raw: &str) -> Result<Algorithm, String> {
    let alg = Algorithm::from_str(raw.trim()).map_err(|_| {
        "JWT_ALGORITHM is invalid or unsupported; supported values: HS256, HS384, HS512".to_string()
    })?;

    match alg {
        Algorithm::HS256 | Algorithm::HS384 | Algorithm::HS512 => Ok(alg),
        _ => Err(
            "JWT_ALGORITHM is invalid or unsupported; supported values: HS256, HS384, HS512"
                .to_string(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn with_env(vars: &[(&str, Option<&str>)], f: impl FnOnce()) {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let old: Vec<(String, Option<String>)> = vars
            .iter()
            .map(|(k, _)| (k.to_string(), env::var(k).ok()))
            .collect();
        for (k, v) in vars {
            unsafe {
                match v {
                    Some(val) => env::set_var(k, val),
                    None => env::remove_var(k),
                }
            }
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        for (k, v) in old {
            unsafe {
                match v {
                    Some(val) => env::set_var(&k, val),
                    None => env::remove_var(&k),
                }
            }
        }
        if let Err(panic) = result {
            std::panic::resume_unwind(panic);
        }
    }

    fn base_env() -> Vec<(&'static str, Option<&'static str>)> {
        vec![
            (
                "JWT_SECRET",
                Some("test-secret-key-for-integration-tests-1234567890"),
            ),
            ("JWT_ALGORITHM", Some("HS256")),
            ("ACCESS_TOKEN_EXPIRY_MINUTES", Some("15")),
            ("REFRESH_TOKEN_EXPIRY_DAYS", Some("30")),
            ("REFRESH_COOKIE_NAME", Some("refresh_token")),
            ("REFRESH_COOKIE_SECURE", Some("false")),
            ("REFRESH_COOKIE_PATH", Some("/auth")),
            ("REFRESH_COOKIE_SAMESITE", Some("Lax")),
            (
                "FRONTEND_ORIGINS",
                Some("http://localhost:5173,http://127.0.0.1:5173"),
            ),
            ("TRUST_PROXY_HEADERS", Some("false")),
            ("REFRESH_TOKEN_CLEANUP_ENABLED", Some("false")),
            ("REFRESH_TOKEN_CLEANUP_INTERVAL_SECS", Some("3600")),
            ("REFRESH_TOKEN_CLEANUP_RETENTION_DAYS", Some("30")),
            ("REFRESH_TOKEN_CLEANUP_BATCH_SIZE", Some("500")),
        ]
    }

    #[test]
    fn jwt_secret_missing_is_rejected() {
        let mut vars = base_env();
        vars.retain(|(k, _)| *k != "JWT_SECRET");
        vars.push(("JWT_SECRET", None));
        with_env(&vars, || {
            let err = AuthConfig::from_env().unwrap_err();
            assert!(err.contains("JWT_SECRET"));
            assert!(!err.to_lowercase().contains("secret-key-for-integration"));
        });
    }

    #[test]
    fn jwt_secret_placeholder_is_rejected() {
        let mut vars = base_env();
        vars.retain(|(k, _)| *k != "JWT_SECRET");
        vars.push((
            "JWT_SECRET",
            Some("REPLACE_WITH_A_STRONG_RANDOM_SECRET_AT_LEAST_32_BYTES"),
        ));
        with_env(&vars, || {
            let err = AuthConfig::from_env().unwrap_err();
            assert!(err.contains("placeholder") || err.contains("strong, random secret"));
        });
    }

    #[test]
    fn jwt_secret_weak_is_rejected() {
        let mut vars = base_env();
        vars.retain(|(k, _)| *k != "JWT_SECRET");
        vars.push(("JWT_SECRET", Some("short-secret")));
        with_env(&vars, || {
            let err = AuthConfig::from_env().unwrap_err();
            assert!(err.contains("too weak"));
        });
    }

    #[test]
    fn jwt_algorithm_must_be_supported() {
        let mut vars = base_env();
        vars.retain(|(k, _)| *k != "JWT_ALGORITHM");
        vars.push(("JWT_ALGORITHM", Some("RS256")));
        with_env(&vars, || {
            let err = AuthConfig::from_env().unwrap_err();
            assert!(err.contains("JWT_ALGORITHM"));
        });
    }

    #[test]
    fn jwt_algorithm_defaults_to_hs256() {
        let mut vars = base_env();
        vars.retain(|(k, _)| *k != "JWT_ALGORITHM");
        vars.push(("JWT_ALGORITHM", None));
        with_env(&vars, || {
            let cfg = AuthConfig::from_env().unwrap();
            assert_eq!(cfg.jwt_algorithm, Algorithm::HS256);
        });
    }

    #[test]
    fn parse_jwt_algorithm_rejects_invalid_values() {
        assert!(parse_jwt_algorithm_value("none").is_err());
        assert!(parse_jwt_algorithm_value("RS256").is_err());
        assert!(parse_jwt_algorithm_value("garbage").is_err());
        assert_eq!(
            parse_jwt_algorithm_value("HS384").unwrap(),
            Algorithm::HS384
        );
    }
}
