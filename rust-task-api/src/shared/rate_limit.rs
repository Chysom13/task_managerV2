use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::Mutex,
    time::{Duration, Instant},
};

use axum::{
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use serde::Serialize;
use tracing::warn;

use crate::shared::{errors::ApiError, state::AppState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RateLimitScope {
    Register,
    Login,
    Refresh,
    Logout,
    LogoutAll,
}

impl RateLimitScope {
    fn as_str(self) -> &'static str {
        match self {
            Self::Register => "register",
            Self::Login => "login",
            Self::Refresh => "refresh",
            Self::Logout => "logout",
            Self::LogoutAll => "logout_all",
        }
    }
}

#[derive(Debug, Clone)]
pub struct RateLimitRule {
    pub max_requests: u32,
    pub window: Duration,
}

#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    pub trust_proxy_headers: bool,
    pub register: RateLimitRule,
    pub login: RateLimitRule,
    pub login_failure: RateLimitRule,
    pub refresh: RateLimitRule,
    pub logout: RateLimitRule,
    pub logout_all: RateLimitRule,
}

impl RateLimitConfig {
    pub fn rule_for(&self, scope: RateLimitScope) -> &RateLimitRule {
        match scope {
            RateLimitScope::Register => &self.register,
            RateLimitScope::Login => &self.login,
            RateLimitScope::Refresh => &self.refresh,
            RateLimitScope::Logout => &self.logout,
            RateLimitScope::LogoutAll => &self.logout_all,
        }
    }
}

#[derive(Debug)]
struct CounterEntry {
    count: u32,
    window_start: Instant,
}

#[derive(Debug, Default)]
struct RateLimitState {
    counters: HashMap<String, CounterEntry>,
}

#[derive(Debug)]
pub struct RateLimiter {
    config: RateLimitConfig,
    state: Mutex<RateLimitState>,
}

#[derive(Debug, Clone, Copy)]
pub struct RateLimitDecision {
    pub allowed: bool,
    pub retry_after_secs: u64,
}

#[derive(Debug, Serialize)]
struct RateLimitBody {
    message: String,
}

impl RateLimiter {
    pub fn new(config: RateLimitConfig) -> Self {
        Self {
            config,
            state: Mutex::new(RateLimitState::default()),
        }
    }

    pub fn config(&self) -> &RateLimitConfig {
        &self.config
    }

    pub fn check(&self, scope: RateLimitScope, key: &str) -> RateLimitDecision {
        let rule = self.config.rule_for(scope).clone();
        self.check_rule(scope.as_str(), key, &rule)
    }

    pub fn record(&self, scope: RateLimitScope, key: &str) -> RateLimitDecision {
        let rule = self.config.rule_for(scope).clone();
        self.record_rule(scope.as_str(), key, &rule)
    }

    pub fn check_login_failure(&self, key: &str) -> RateLimitDecision {
        let rule = self.config.login_failure.clone();
        self.check_rule("login_failure", key, &rule)
    }

    pub fn record_login_failure(&self, key: &str) -> RateLimitDecision {
        let rule = self.config.login_failure.clone();
        self.record_rule("login_failure", key, &rule)
    }

    pub fn clear_login_failures(&self, key: &str) {
        let mut state = match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        let storage_key = format!("login_failure:{key}");
        state.counters.remove(&storage_key);
    }

    fn check_rule(&self, scope: &str, key: &str, rule: &RateLimitRule) -> RateLimitDecision {
        let now = Instant::now();
        let mut state = match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        self.cleanup_expired(&mut state, now);
        let storage_key = format!("{scope}:{key}");
        match state.counters.get(&storage_key) {
            Some(entry) => {
                let elapsed = now.saturating_duration_since(entry.window_start);
                if elapsed >= rule.window {
                    RateLimitDecision {
                        allowed: true,
                        retry_after_secs: 0,
                    }
                } else if entry.count >= rule.max_requests {
                    let retry_after = rule.window.saturating_sub(elapsed).as_secs().max(1);
                    RateLimitDecision {
                        allowed: false,
                        retry_after_secs: retry_after,
                    }
                } else {
                    RateLimitDecision {
                        allowed: true,
                        retry_after_secs: 0,
                    }
                }
            }
            None => RateLimitDecision {
                allowed: true,
                retry_after_secs: 0,
            },
        }
    }

    fn record_rule(&self, scope: &str, key: &str, rule: &RateLimitRule) -> RateLimitDecision {
        let now = Instant::now();
        let mut state = match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        self.cleanup_expired(&mut state, now);
        let storage_key = format!("{scope}:{key}");
        let entry = state.counters.entry(storage_key).or_insert(CounterEntry {
            count: 0,
            window_start: now,
        });
        let elapsed = now.saturating_duration_since(entry.window_start);
        if elapsed >= rule.window {
            entry.count = 0;
            entry.window_start = now;
        }
        if entry.count >= rule.max_requests {
            let retry_after = rule
                .window
                .saturating_sub(now.saturating_duration_since(entry.window_start))
                .as_secs()
                .max(1);
            return RateLimitDecision {
                allowed: false,
                retry_after_secs: retry_after,
            };
        }
        entry.count += 1;
        let _retry_after = if entry.count >= rule.max_requests {
            rule.window
                .saturating_sub(now.saturating_duration_since(entry.window_start))
                .as_secs()
                .max(1)
        } else {
            0
        };
        RateLimitDecision {
            allowed: true,
            retry_after_secs: 0,
        }
    }

    fn cleanup_expired(&self, state: &mut RateLimitState, now: Instant) {
        let max_window = self
            .config
            .register
            .window
            .max(self.config.login.window)
            .max(self.config.login_failure.window)
            .max(self.config.refresh.window)
            .max(self.config.logout.window)
            .max(self.config.logout_all.window);
        let cutoff = max_window.saturating_mul(2);
        state
            .counters
            .retain(|_, entry| now.saturating_duration_since(entry.window_start) <= cutoff);
    }

    #[cfg(test)]
    fn counter_len(&self) -> usize {
        let state = match self.state.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        state.counters.len()
    }
}

pub fn client_ip(
    headers: &HeaderMap,
    connect_ip: Option<IpAddr>,
    trust_proxy_headers: bool,
) -> String {
    if trust_proxy_headers {
        // SECURITY BOUNDARY (narrow, intentionally limited):
        // - Trust forwarded headers ONLY when the Rust API is reachable exclusively
        //   through a trusted reverse proxy that sanitizes/overwrites forwarding headers.
        // - Direct public access to the backend must be blocked.
        // - Recommended initial deployment: proxy emits a single sanitized client IP in
        //   X-Forwarded-For (or X-Real-IP). Do not trust arbitrary multi-proxy chains.
        // - This code does not implement trusted-proxy-chain validation; for multiple
        //   trusted proxy hops, normalize to one trusted client IP at the edge before
        //   enabling TRUST_PROXY_HEADERS, or keep TRUST_PROXY_HEADERS=false.
        if let Some(ip) = forwarded_for_ip(headers) {
            return ip.to_string();
        }
        if let Some(ip) = real_ip(headers) {
            return ip.to_string();
        }
    }
    // Safe default: ignore forwarded headers and use the socket peer IP.
    connect_ip
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "unknown".to_string())
}

fn forwarded_for_ip(headers: &HeaderMap) -> Option<IpAddr> {
    let raw = headers.get("x-forwarded-for")?.to_str().ok()?;
    // Rightmost XFF value is used as a narrow single-trusted-hop assumption
    // (trusted proxy appends/overwrites and the closest hop is rightmost).
    // This DOES NOT reliably recover the original client IP from arbitrary or
    // multi-proxy chains; malformed/unparseable values are rejected (no fallback to
    // arbitrary strings) so callers fall back to X-Real-IP/connect IP.
    let last = raw.rsplit(',').next()?.trim();
    last.parse::<IpAddr>().ok()
}

fn real_ip(headers: &HeaderMap) -> Option<IpAddr> {
    let raw = headers.get("x-real-ip")?.to_str().ok()?;
    raw.trim().parse::<IpAddr>().ok()
}

pub fn normalize_login_identifier(email: &str) -> String {
    let normalized = email.trim().to_lowercase();
    let digest = Sha256::digest(normalized.as_bytes());
    hex::encode(digest)
}

pub fn rate_limited_response(retry_after_secs: u64) -> Response {
    let mut response = (
        StatusCode::TOO_MANY_REQUESTS,
        axum::Json(RateLimitBody {
            message: "Too many requests. Please try again later.".to_string(),
        }),
    )
        .into_response();
    if let Ok(value) = retry_after_secs.max(1).to_string().parse() {
        response.headers_mut().insert("Retry-After", value);
    }
    response
}

pub async fn rate_limit_middleware(
    State(state): State<std::sync::Arc<AppState>>,
    request: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let path = request.uri().path().to_string();
    let scope = match (request.method().as_str(), path.as_str()) {
        ("POST", "/auth/register") => Some(RateLimitScope::Register),
        ("POST", "/auth/login") => Some(RateLimitScope::Login),
        ("POST", "/auth/refresh") => Some(RateLimitScope::Refresh),
        ("POST", "/auth/logout") => Some(RateLimitScope::Logout),
        ("POST", "/auth/logout-all") => Some(RateLimitScope::LogoutAll),
        _ => None,
    };

    let Some(scope) = scope else {
        return Ok(next.run(request).await);
    };

    let connect_ip = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|info| info.0.ip());
    let ip = client_ip(
        request.headers(),
        connect_ip,
        state.rate_limiter.config().trust_proxy_headers,
    );
    let key = format!("{}:{ip}", scope.as_str());
    let decision = state.rate_limiter.record(scope, &key);
    if !decision.allowed {
        warn!(scope = scope.as_str(), "rate limit exceeded");
        return Ok(rate_limited_response(decision.retry_after_secs));
    }

    Ok(next.run(request).await)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn cfg() -> RateLimitConfig {
        RateLimitConfig {
            trust_proxy_headers: false,
            register: RateLimitRule {
                max_requests: 2,
                window: Duration::from_millis(50),
            },
            login: RateLimitRule {
                max_requests: 2,
                window: Duration::from_millis(50),
            },
            login_failure: RateLimitRule {
                max_requests: 2,
                window: Duration::from_millis(50),
            },
            refresh: RateLimitRule {
                max_requests: 2,
                window: Duration::from_millis(50),
            },
            logout: RateLimitRule {
                max_requests: 2,
                window: Duration::from_millis(50),
            },
            logout_all: RateLimitRule {
                max_requests: 2,
                window: Duration::from_millis(50),
            },
        }
    }

    #[test]
    fn record_limits_and_expires() {
        let rl = RateLimiter::new(cfg());
        assert!(rl.record(RateLimitScope::Register, "ip:1").allowed);
        assert!(rl.record(RateLimitScope::Register, "ip:1").allowed);
        assert!(!rl.record(RateLimitScope::Register, "ip:1").allowed);
        std::thread::sleep(Duration::from_millis(120));
        assert!(rl.record(RateLimitScope::Register, "ip:1").allowed);
    }

    #[test]
    fn cleanup_removes_expired_entries() {
        let rl = RateLimiter::new(cfg());
        assert!(rl.record(RateLimitScope::Login, "ip:2").allowed);
        assert_eq!(rl.counter_len(), 1);
        std::thread::sleep(Duration::from_millis(120));
        // triggers cleanup on next operation
        assert!(rl.record(RateLimitScope::Refresh, "ip:3").allowed);
        assert_eq!(rl.counter_len(), 1);
    }

    #[test]
    fn client_ip_ignores_forwarded_headers_when_not_trusted() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", HeaderValue::from_static("203.0.113.10"));
        headers.insert("x-real-ip", HeaderValue::from_static("203.0.113.11"));
        let connect = Some("10.0.0.5".parse().unwrap());
        assert_eq!(client_ip(&headers, connect, false), "10.0.0.5");
    }

    #[test]
    fn client_ip_uses_rightmost_forwarded_for_when_trusted() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("198.51.100.1, 203.0.113.77"),
        );
        let connect = Some("10.0.0.5".parse().unwrap());
        assert_eq!(client_ip(&headers, connect, true), "203.0.113.77");
    }

    #[test]
    fn client_ip_falls_back_to_real_ip_then_connect_ip() {
        let mut headers = HeaderMap::new();
        headers.insert("x-real-ip", HeaderValue::from_static("203.0.113.88"));
        let connect = Some("10.0.0.5".parse().unwrap());
        assert_eq!(client_ip(&headers, connect, true), "203.0.113.88");
        headers.remove("x-real-ip");
        assert_eq!(client_ip(&headers, connect, true), "10.0.0.5");
    }

    #[test]
    fn client_ip_rejects_malformed_forwarded_values_and_falls_back_safely() {
        let mut headers = HeaderMap::new();
        headers.insert(
            "x-forwarded-for",
            HeaderValue::from_static("not-an-ip, also-bad"),
        );
        headers.insert("x-real-ip", HeaderValue::from_static("still-bad"));
        let connect = Some("10.0.0.9".parse().unwrap());

        // Arbitrary/malformed forwarded values must not become rate-limit identity.
        assert_eq!(client_ip(&headers, connect, true), "10.0.0.9");

        headers.remove("x-real-ip");
        assert_eq!(client_ip(&headers, connect, true), "10.0.0.9");

        headers.clear();
        assert_eq!(client_ip(&headers, None, true), "unknown");
    }

    #[test]
    fn client_ip_uses_valid_real_ip_when_xff_is_malformed() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-for", HeaderValue::from_static("garbage"));
        headers.insert("x-real-ip", HeaderValue::from_static("203.0.113.99"));
        let connect = Some("10.0.0.5".parse().unwrap());
        assert_eq!(client_ip(&headers, connect, true), "203.0.113.99");
    }
}
