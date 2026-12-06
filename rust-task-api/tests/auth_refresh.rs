use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;

use axum::http::{
    HeaderValue, Method,
    header::{AUTHORIZATION, CONTENT_TYPE},
};
use chrono::{Duration as ChronoDuration, Utc};
use jsonwebtoken::{EncodingKey, Header, encode};
use reqwest::{Client, StatusCode, redirect::Policy};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::PgPool;
use tokio::net::TcpListener;
use tower_http::cors::{AllowOrigin, CorsLayer};
use uuid::Uuid;

use rust_task_api::{
    config::auth::{AuthConfig, SameSiteSetting},
    routes::router::create_router,
    shared::{
        rate_limit::{RateLimitConfig, RateLimitRule, RateLimiter},
        state::AppState,
    },
};

static TEST_DB_LOCK: Mutex<()> = Mutex::const_new(());

struct TestApp {
    base_url: String,
    pool: PgPool,
    _handle: tokio::task::JoinHandle<()>,
    _guard: tokio::sync::MutexGuard<'static, ()>,
}

fn test_config() -> AuthConfig {
    AuthConfig {
        jwt_secret: "test-secret-key-for-integration-tests-1234567890".to_string(),
        jwt_algorithm: jsonwebtoken::Algorithm::HS256,
        access_token_expiry_minutes: 15,
        refresh_token_expiry_days: 30,
        refresh_cookie_name: "refresh_token".to_string(),
        refresh_cookie_secure: false,
        refresh_cookie_path: "/auth".to_string(),
        refresh_cookie_same_site: SameSiteSetting::Lax,
        frontend_origins: vec![
            "http://localhost:5173".to_string(),
            "http://127.0.0.1:5173".to_string(),
        ],
        rate_limit: test_rate_limit_config(),
        refresh_cleanup_enabled: false,
        refresh_cleanup_interval_secs: 3600,
        refresh_cleanup_retention_days: 30,
        refresh_cleanup_batch_size: 500,
    }
}

fn test_rate_limit_config() -> RateLimitConfig {
    RateLimitConfig {
        trust_proxy_headers: false,
        register: RateLimitRule {
            max_requests: 1000,
            window: Duration::from_secs(60),
        },
        login: RateLimitRule {
            max_requests: 1000,
            window: Duration::from_secs(60),
        },
        login_failure: RateLimitRule {
            max_requests: 1000,
            window: Duration::from_secs(900),
        },
        refresh: RateLimitRule {
            max_requests: 1000,
            window: Duration::from_secs(60),
        },
        logout: RateLimitRule {
            max_requests: 1000,
            window: Duration::from_secs(60),
        },
        logout_all: RateLimitRule {
            max_requests: 1000,
            window: Duration::from_secs(60),
        },
    }
}

async fn spawn_app() -> TestApp {
    let guard = TEST_DB_LOCK.lock().await;
    let db_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://postgres@localhost:5432/rust_task_manager_test".to_string()
    });
    let pool = PgPool::connect(&db_url).await.expect("connect test db");
    sqlx::query("TRUNCATE TABLE refresh_tokens, tasks, users RESTART IDENTITY CASCADE")
        .execute(&pool)
        .await
        .expect("truncate tables");

    let auth_config = test_config();
    let allowed_origins: Vec<HeaderValue> = auth_config
        .frontend_origins
        .iter()
        .map(|o| o.parse().unwrap())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .allow_credentials(true);

    let rate_limiter = Arc::new(RateLimiter::new(auth_config.rate_limit.clone()));
    let state = Arc::new(AppState::new(pool.clone(), auth_config, rate_limiter));
    let app = create_router(state).layer(cors);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        .unwrap();
    });
    tokio::time::sleep(Duration::from_millis(40)).await;

    TestApp {
        base_url: format!("http://{}", addr),
        pool,
        _handle: handle,
        _guard: guard,
    }
}

fn client() -> Client {
    Client::builder()
        .redirect(Policy::none())
        .cookie_store(true)
        .build()
        .unwrap()
}

fn client_no_cookies() -> Client {
    Client::builder().redirect(Policy::none()).build().unwrap()
}

fn unique_email(prefix: &str) -> String {
    format!("{}+{}@example.com", prefix, Uuid::new_v4())
}
fn unique_username(prefix: &str) -> String {
    let id = Uuid::new_v4().simple().to_string();
    format!("{}_{}", prefix, &id[..12])
}
fn get_set_cookie_headers(resp: &reqwest::Response) -> Vec<String> {
    resp.headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(|s| s.to_string()))
        .collect()
}
fn cookie_value(set_cookie: &str, name: &str) -> Option<String> {
    let first = set_cookie.split(';').next()?.trim();
    let (k, v) = first.split_once('=')?;
    if k == name { Some(v.to_string()) } else { None }
}
fn hash_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

#[derive(Serialize)]
struct TestClaims {
    sub: String,
    exp: usize,
}

fn signed_access_token(
    user_id: i32,
    exp: usize,
    secret: &[u8],
    alg: jsonwebtoken::Algorithm,
) -> String {
    let claims = TestClaims {
        sub: user_id.to_string(),
        exp,
    };
    encode(
        &Header::new(alg),
        &claims,
        &EncodingKey::from_secret(secret).unwrap(),
    )
    .unwrap()
}

fn expired_access_token(user_id: i32) -> String {
    signed_access_token(
        user_id,
        (Utc::now() - ChronoDuration::minutes(10)).timestamp() as usize,
        b"test-secret-key-for-integration-tests-1234567890",
        jsonwebtoken::Algorithm::HS256,
    )
}

async fn register(
    app: &TestApp,
    c: &Client,
    email: &str,
    username: &str,
    password: &str,
) -> reqwest::Response {
    c.post(format!("{}/auth/register", app.base_url))
        .header("Origin", "http://localhost:5173")
        .json(&json!({"email": email, "username": username, "password": password}))
        .send()
        .await
        .unwrap()
}
async fn login(app: &TestApp, c: &Client, email: &str, password: &str) -> reqwest::Response {
    c.post(format!("{}/auth/login", app.base_url))
        .header("Origin", "http://localhost:5173")
        .json(&json!({"email": email, "password": password}))
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn auth_refresh_full_flow_and_regressions() {
    let app = spawn_app().await;
    let c = client();
    let email = unique_email("alice");
    let username = unique_username("alice");
    let password = "Password123!";

    // Register
    let reg = register(&app, &c, &email, &username, password).await;
    assert_eq!(reg.status(), StatusCode::CREATED);
    let set = get_set_cookie_headers(&reg);
    let refresh_cookie = set
        .iter()
        .find(|c| c.starts_with("refresh_token="))
        .unwrap()
        .clone();
    let lc = refresh_cookie.to_ascii_lowercase();
    assert!(lc.contains("httponly"));
    assert!(refresh_cookie.contains("Path=/auth"));
    assert!(lc.contains("samesite=lax"));
    assert!(refresh_cookie.contains("Max-Age=2592000"));
    assert!(!lc.contains("secure")); // test config

    let reg_body: Value = reg.json().await.unwrap();
    assert_eq!(reg_body["token_type"], "Bearer");
    assert_eq!(reg_body["expires_in"], 900);
    assert_eq!(reg_body["user"]["email"], email);
    assert!(reg_body.get("refresh_token").is_none());
    let user_id = reg_body["user"]["id"].as_i64().unwrap() as i32;
    let access = reg_body["access_token"].as_str().unwrap().to_string();

    // DB hash stored, raw not stored
    let raw = cookie_value(&refresh_cookie, "refresh_token").unwrap();
    let stored_hash: Vec<u8> =
        sqlx::query_scalar("SELECT token_hash FROM refresh_tokens WHERE user_id=$1")
            .bind(user_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(stored_hash, hash_token(&raw));
    let count_raw: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM refresh_tokens WHERE encode(token_hash,'hex')=$1")
            .bind(&raw)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(count_raw, 0);

    let user_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE email=$1")
        .bind(&email)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(user_count, 1);
    let token_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM refresh_tokens WHERE user_id=$1")
            .bind(user_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(token_count, 1);

    // Duplicate registration should not create user/session
    let dup = client_no_cookies()
        .post(format!("{}/auth/register", app.base_url))
        .header("Origin", "http://localhost:5173")
        .json(&json!({"email": email, "username": unique_username("dup"), "password": password}))
        .send()
        .await
        .unwrap();
    assert_eq!(dup.status(), StatusCode::CONFLICT);
    let user_count_after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE email=$1")
        .bind(&email)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(user_count_after, 1);
    let total_tokens_after: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM refresh_tokens")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(total_tokens_after, 1);

    // Login creates separate family
    let c2 = client();
    let login_resp = login(&app, &c2, &email, password).await;
    assert_eq!(login_resp.status(), StatusCode::OK);
    let families: i64 =
        sqlx::query_scalar("SELECT COUNT(DISTINCT family_id) FROM refresh_tokens WHERE user_id=$1")
            .bind(user_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(families, 2);

    // /auth/me
    let me = c
        .get(format!("{}/auth/me", app.base_url))
        .bearer_auth(&access)
        .send()
        .await
        .unwrap();
    assert_eq!(me.status(), StatusCode::OK);
    assert_eq!(me.json::<Value>().await.unwrap()["email"], email);

    // profile update
    let new_username = unique_username("alice2");
    let prof = c
        .patch(format!("{}/auth/profile", app.base_url))
        .bearer_auth(&access)
        .json(&json!({"username": new_username}))
        .send()
        .await
        .unwrap();
    assert_eq!(prof.status(), StatusCode::OK);

    // Refresh
    let refresh = c
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .send()
        .await
        .unwrap();
    assert_eq!(refresh.status(), StatusCode::OK);
    let refresh_set = get_set_cookie_headers(&refresh);
    let new_cookie = refresh_set
        .iter()
        .find(|c| c.starts_with("refresh_token="))
        .unwrap();
    let new_raw = cookie_value(new_cookie, "refresh_token").unwrap();
    assert_ne!(new_raw, raw);
    let rb: Value = refresh.json().await.unwrap();
    assert_eq!(rb["token_type"], "Bearer");
    assert!(rb.get("refresh_token").is_none());

    // Old revoked
    let old_revoked: bool =
        sqlx::query_scalar("SELECT revoked_at IS NOT NULL FROM refresh_tokens WHERE token_hash=$1")
            .bind(hash_token(&raw))
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(old_revoked);

    // Old reused -> 401, family revoked, new token also unusable
    let old_client = client_no_cookies();
    let reuse = old_client
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", format!("refresh_token={}", raw))
        .send()
        .await
        .unwrap();
    assert_eq!(reuse.status(), StatusCode::UNAUTHORIZED);
    let reuse_set = get_set_cookie_headers(&reuse);
    assert!(reuse_set.iter().any(|c| c.contains("Max-Age=0")));

    let new_client = client_no_cookies();
    let after = new_client
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", format!("refresh_token={}", new_raw))
        .send()
        .await
        .unwrap();
    assert_eq!(after.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn invalid_refresh_tokens_and_origin_checks() {
    let app = spawn_app().await;
    let c = client_no_cookies();

    // missing cookie
    let missing = c
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .send()
        .await
        .unwrap();
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);

    // invalid origin
    let bad_origin = c
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://evil.example")
        .header("Cookie", "refresh_token=abc")
        .send()
        .await
        .unwrap();
    assert_eq!(bad_origin.status(), StatusCode::FORBIDDEN);

    // missing origin
    let no_origin = c
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Cookie", "refresh_token=abc")
        .send()
        .await
        .unwrap();
    assert_eq!(no_origin.status(), StatusCode::FORBIDDEN);

    // unknown token
    let unknown = c
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", "refresh_token=not-a-real-token")
        .send()
        .await
        .unwrap();
    assert_eq!(unknown.status(), StatusCode::UNAUTHORIZED);

    // malformed/garbage
    let malformed = c
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", "refresh_token=%00%01bad")
        .send()
        .await
        .unwrap();
    assert_eq!(malformed.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn logout_logout_all_and_task_regression() {
    let app = spawn_app().await;
    let c = client();
    let email = unique_email("bob");
    let username = unique_username("bob");
    let password = "Password123!";

    let reg = register(&app, &c, &email, &username, password).await;
    assert_eq!(reg.status(), StatusCode::CREATED);
    let reg_body: Value = reg.json().await.unwrap();
    let token = reg_body["access_token"].as_str().unwrap();
    let user_id = reg_body["user"]["id"].as_i64().unwrap() as i32;

    // create task
    let create = c
        .post(format!("{}/tasks", app.base_url))
        .bearer_auth(token)
        .json(&json!({"title":"Task 1","priority":"high"}))
        .send()
        .await
        .unwrap();
    assert_eq!(create.status(), StatusCode::CREATED);
    let task: Value = create.json().await.unwrap();
    let task_id = task["id"].as_i64().unwrap();

    // list tasks
    let list = c
        .get(format!("{}/tasks", app.base_url))
        .bearer_auth(token)
        .send()
        .await
        .unwrap();
    assert_eq!(list.status(), StatusCode::OK);

    // logout clears cookie and revokes family
    let logout = c
        .post(format!("{}/auth/logout", app.base_url))
        .header("Origin", "http://localhost:5173")
        .send()
        .await
        .unwrap();
    assert_eq!(logout.status(), StatusCode::OK);
    let logout_set = get_set_cookie_headers(&logout);
    assert!(logout_set.iter().any(|s| s.contains("Max-Age=0")));

    let active: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM refresh_tokens WHERE user_id=$1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    // login may have created none; register created one; logout revoked it
    assert_eq!(active, 0);

    // repeated logout safe
    let logout2 = c
        .post(format!("{}/auth/logout", app.base_url))
        .header("Origin", "http://localhost:5173")
        .send()
        .await
        .unwrap();
    assert_eq!(logout2.status(), StatusCode::OK);

    // logout-all requires auth and revokes all families
    let c3 = client();
    let login_resp = login(&app, &c3, &email, password).await;
    let login_body: Value = login_resp.json().await.unwrap();
    let token2 = login_body["access_token"].as_str().unwrap();
    let _ = login(&app, &client(), &email, password).await; // another family
    let logout_all = c3
        .post(format!("{}/auth/logout-all", app.base_url))
        .header("Origin", "http://localhost:5173")
        .bearer_auth(token2)
        .send()
        .await
        .unwrap();
    assert_eq!(logout_all.status(), StatusCode::OK);
    let active2: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM refresh_tokens WHERE user_id=$1 AND revoked_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(active2, 0);

    // task ownership regression: second user cannot access first user's task
    let c_other = client();
    let other_email = unique_email("other");
    let other_username = unique_username("other");
    let reg2 = register(&app, &c_other, &other_email, &other_username, password).await;
    let reg2_body: Value = reg2.json().await.unwrap();
    let other_token = reg2_body["access_token"].as_str().unwrap();
    let get_other = c_other
        .delete(format!("{}/tasks/{}", app.base_url, task_id))
        .bearer_auth(other_token)
        .send()
        .await
        .unwrap();
    let status = get_other.status();
    assert!(
        status == StatusCode::NOT_FOUND || status == StatusCode::FORBIDDEN,
        "unexpected ownership status: {status}"
    );
}

#[tokio::test]
async fn reuse_detection_and_concurrent_refresh() {
    let app = spawn_app().await;
    let password = "Password123!";

    // user A
    let c_a = client_no_cookies();
    let email_a = unique_email("reusea");
    let user_a = unique_username("reusea");
    let reg_a = register(&app, &client(), &email_a, &user_a, password).await;
    let reg_a_set = get_set_cookie_headers(&reg_a);
    let token_a = cookie_value(
        reg_a_set
            .iter()
            .find(|c| c.starts_with("refresh_token="))
            .unwrap(),
        "refresh_token",
    )
    .unwrap();
    let reg_a_body: Value = reg_a.json().await.unwrap();
    let a_user_id = reg_a_body["user"]["id"].as_i64().unwrap() as i32;

    // separate session B for same user should remain valid after A family reuse
    let c_b_session = client();
    let _ = login(&app, &c_b_session, &email_a, password).await;

    // refresh A -> B
    let refresh_a = c_a
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", format!("refresh_token={}", token_a))
        .send()
        .await
        .unwrap();
    assert_eq!(refresh_a.status(), StatusCode::OK);
    let token_b = cookie_value(
        get_set_cookie_headers(&refresh_a)
            .iter()
            .find(|c| c.starts_with("refresh_token="))
            .unwrap(),
        "refresh_token",
    )
    .unwrap();

    // reuse A again -> family revoked, B unusable
    let reuse = c_a
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", format!("refresh_token={}", token_a))
        .send()
        .await
        .unwrap();
    assert_eq!(reuse.status(), StatusCode::UNAUTHORIZED);
    let b_after = c_a
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", format!("refresh_token={}", token_b))
        .send()
        .await
        .unwrap();
    assert_eq!(b_after.status(), StatusCode::UNAUTHORIZED);

    // separate session still valid
    let b_me = c_b_session
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .send()
        .await
        .unwrap();
    assert_eq!(b_me.status(), StatusCode::OK);

    // another user's family unaffected
    let other_email = unique_email("otheru");
    let other_user = unique_username("otheru");
    let c_other = client();
    let _ = register(&app, &c_other, &other_email, &other_user, password).await;
    let other_refresh = c_other
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .send()
        .await
        .unwrap();
    assert_eq!(other_refresh.status(), StatusCode::OK);

    // concurrent refresh: same token sent twice
    let c_conc = client_no_cookies();
    let email_c = unique_email("conc");
    let user_c = unique_username("conc");
    let reg_c = register(&app, &client(), &email_c, &user_c, password).await;
    let reg_c_set = get_set_cookie_headers(&reg_c);
    let token_c = cookie_value(
        reg_c_set
            .iter()
            .find(|c| c.starts_with("refresh_token="))
            .unwrap(),
        "refresh_token",
    )
    .unwrap();

    let req1 = c_conc
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", format!("refresh_token={}", token_c))
        .send();
    let req2 = c_conc
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", format!("refresh_token={}", token_c))
        .send();
    let (r1, r2) = tokio::join!(req1, req2);
    let r1 = r1.unwrap();
    let r2 = r2.unwrap();
    let statuses = vec![r1.status(), r2.status()];
    let ok_count = statuses.iter().filter(|s| **s == StatusCode::OK).count();
    let unauthorized_count = statuses
        .iter()
        .filter(|s| **s == StatusCode::UNAUTHORIZED)
        .count();
    assert!(
        ok_count <= 1,
        "at most one concurrent refresh should succeed: {:?}",
        statuses
    );
    assert_eq!(
        ok_count + unauthorized_count,
        2,
        "unexpected statuses: {:?}",
        statuses
    );

    let family_id: uuid::Uuid =
        sqlx::query_scalar("SELECT family_id FROM refresh_tokens WHERE token_hash=$1")
            .bind(hash_token(&token_c))
            .fetch_one(&app.pool)
            .await
            .unwrap();
    let active_in_family: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM refresh_tokens WHERE family_id=$1 AND revoked_at IS NULL",
    )
    .bind(family_id)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    // Either 1 (winner rotated, loser failed before revocation? unlikely with our design) or 0 (loser/reuse detection revoked family)
    assert!(
        active_in_family <= 1,
        "no multiple active replacements; got {active_in_family}"
    );
    let total_in_family: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM refresh_tokens WHERE family_id=$1")
            .bind(family_id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(
        total_in_family <= 2,
        "no orphaned extra tokens; got {total_in_family}"
    );

    // Ensure no partial state: replaced token should be revoked if replacement exists
    let inconsistent: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM refresh_tokens WHERE family_id=$1 AND replaced_by IS NOT NULL AND revoked_at IS NULL"
    ).bind(family_id).fetch_one(&app.pool).await.unwrap();
    assert_eq!(inconsistent, 0);

    // silence unused warning in case id not used
    let _ = a_user_id;
}

#[tokio::test]
async fn registration_is_atomic_and_rolls_back_user_on_refresh_persistence_failure() {
    let app = spawn_app().await;
    let c = client_no_cookies();
    let email = unique_email("rollback");
    let username = unique_username("rollback");
    let password = "Password123!";

    sqlx::query(
        r#"
        CREATE OR REPLACE FUNCTION fail_refresh_insert_for_test() RETURNS trigger AS $$
        DECLARE
            target_email TEXT;
        BEGIN
            SELECT email INTO target_email FROM users WHERE id = NEW.user_id;
            IF target_email LIKE 'rollback+%@example.com' THEN
                RAISE EXCEPTION 'forced refresh insert failure for test';
            END IF;
            RETURN NEW;
        END;
        $$ LANGUAGE plpgsql;
        "#,
    )
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query("DROP TRIGGER IF EXISTS fail_refresh_insert_test_trigger ON refresh_tokens")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query(
        r#"
        CREATE TRIGGER fail_refresh_insert_test_trigger
        BEFORE INSERT ON refresh_tokens
        FOR EACH ROW EXECUTE FUNCTION fail_refresh_insert_for_test()
        "#,
    )
    .execute(&app.pool)
    .await
    .unwrap();

    let resp = c
        .post(format!("{}/auth/register", app.base_url))
        .header("Origin", "http://localhost:5173")
        .json(&json!({"email": email, "username": username, "password": password}))
        .send()
        .await
        .unwrap();

    assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let set = get_set_cookie_headers(&resp);
    assert!(
        !set.iter()
            .any(|c| c.starts_with("refresh_token=") && !c.contains("Max-Age=0")),
        "failed registration must not set refresh cookie: {:?}",
        set
    );

    let user_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users WHERE email=$1")
        .bind(&email)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(user_count, 0, "user insert must be rolled back");

    let token_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM refresh_tokens")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(token_count, 0, "no orphaned refresh token rows");

    sqlx::query("DROP TRIGGER IF EXISTS fail_refresh_insert_test_trigger ON refresh_tokens")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("DROP FUNCTION IF EXISTS fail_refresh_insert_for_test()")
        .execute(&app.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn expired_access_and_invalid_refresh_cases() {
    let app = spawn_app().await;
    let c = client();
    let email = unique_email("exp");
    let username = unique_username("exp");
    let password = "Password123!";

    let reg = register(&app, &c, &email, &username, password).await;
    let body: Value = reg.json().await.unwrap();
    let user_id = body["user"]["id"].as_i64().unwrap() as i32;

    let expired = expired_access_token(user_id);
    let me = c
        .get(format!("{}/auth/me", app.base_url))
        .bearer_auth(expired)
        .send()
        .await
        .unwrap();
    assert_eq!(me.status(), StatusCode::UNAUTHORIZED);

    let raw = format!("expired-{}", Uuid::new_v4());
    let family = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO refresh_tokens (user_id, token_hash, family_id, created_at, expires_at) VALUES ($1,$2,$3,$4,$5)",
    )
    .bind(user_id)
    .bind(hash_token(&raw))
    .bind(family)
    .bind(Utc::now() - ChronoDuration::days(31))
    .bind(Utc::now() - ChronoDuration::minutes(5))
    .execute(&app.pool)
    .await
    .unwrap();
    let expired_refresh = client_no_cookies()
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", format!("refresh_token={}", raw))
        .send()
        .await
        .unwrap();
    assert_eq!(expired_refresh.status(), StatusCode::UNAUTHORIZED);

    let raw2 = format!("revoked-{}", Uuid::new_v4());
    let family2 = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO refresh_tokens (user_id, token_hash, family_id, expires_at, revoked_at) VALUES ($1,$2,$3,$4,NOW())",
    )
    .bind(user_id)
    .bind(hash_token(&raw2))
    .bind(family2)
    .bind(Utc::now() + ChronoDuration::days(30))
    .execute(&app.pool)
    .await
    .unwrap();
    let revoked_refresh = client_no_cookies()
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", format!("refresh_token={}", raw2))
        .send()
        .await
        .unwrap();
    assert_eq!(revoked_refresh.status(), StatusCode::UNAUTHORIZED);
}
async fn spawn_app_with_config(mut_fn: impl FnOnce(&mut AuthConfig)) -> TestApp {
    let guard = TEST_DB_LOCK.lock().await;
    let db_url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| {
        "postgres://postgres@localhost:5432/rust_task_manager_test".to_string()
    });
    let pool = PgPool::connect(&db_url).await.expect("connect test db");
    sqlx::query("TRUNCATE TABLE refresh_tokens, tasks, users RESTART IDENTITY CASCADE")
        .execute(&pool)
        .await
        .expect("truncate tables");

    let mut auth_config = test_config();
    mut_fn(&mut auth_config);
    let allowed_origins: Vec<HeaderValue> = auth_config
        .frontend_origins
        .iter()
        .map(|o| o.parse().unwrap())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([AUTHORIZATION, CONTENT_TYPE])
        .allow_credentials(true);

    let rate_limiter = Arc::new(RateLimiter::new(auth_config.rate_limit.clone()));
    let state = Arc::new(AppState::new(pool.clone(), auth_config, rate_limiter));
    let app = create_router(state).layer(cors);
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let addr = listener.local_addr().unwrap();
    let handle = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<std::net::SocketAddr>(),
        )
        .await
        .unwrap();
    });
    tokio::time::sleep(Duration::from_millis(40)).await;

    TestApp {
        base_url: format!("http://{}", addr),
        pool,
        _handle: handle,
        _guard: guard,
    }
}

#[tokio::test]
async fn rate_limiting_register_login_refresh_logout_and_retry_after() {
    let app = spawn_app_with_config(|c| {
        c.rate_limit.trust_proxy_headers = true;
        c.rate_limit.register = RateLimitRule {
            max_requests: 2,
            window: Duration::from_secs(60),
        };
        c.rate_limit.login = RateLimitRule {
            max_requests: 2,
            window: Duration::from_secs(60),
        };
        c.rate_limit.login_failure = RateLimitRule {
            max_requests: 100,
            window: Duration::from_secs(900),
        };
        c.rate_limit.refresh = RateLimitRule {
            max_requests: 2,
            window: Duration::from_secs(60),
        };
        c.rate_limit.logout = RateLimitRule {
            max_requests: 2,
            window: Duration::from_secs(60),
        };
        c.rate_limit.logout_all = RateLimitRule {
            max_requests: 2,
            window: Duration::from_secs(60),
        };
    })
    .await;
    let pw = "Password123!";

    // Register: below then exceed (separate IP)
    let c_reg = client_no_cookies();
    for i in 0..2 {
        let r = c_reg.post(format!("{}/auth/register", app.base_url))
            .header("Origin", "http://localhost:5173")
            .header("X-Forwarded-For", "10.0.0.1")
            .json(&json!({"email": unique_email(&format!("rg{i}")), "username": unique_username(&format!("rg{i}")), "password": pw}))
            .send().await.unwrap();
        assert_eq!(r.status(), StatusCode::CREATED);
    }
    let r_over = c_reg.post(format!("{}/auth/register", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "10.0.0.1")
        .json(&json!({"email": unique_email("rgx"), "username": unique_username("rgx"), "password": pw}))
        .send().await.unwrap();
    assert_eq!(r_over.status(), StatusCode::TOO_MANY_REQUESTS);
    let ra = r_over
        .headers()
        .get("retry-after")
        .and_then(|v| v.to_str().ok())
        .unwrap();
    assert!(ra.parse::<u64>().unwrap() >= 1);
    let body: Value = r_over.json().await.unwrap();
    assert_eq!(
        body["message"],
        "Too many requests. Please try again later."
    );
    assert!(body.get("email").is_none() && body.get("exists").is_none());

    // Login: below then exceed (separate IP)
    let email = unique_email("loginrl");
    let username = unique_username("loginrl");
    let setup = client_no_cookies();
    let reg = setup
        .post(format!("{}/auth/register", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "10.0.0.2")
        .json(&json!({"email": email, "username": username, "password": pw}))
        .send()
        .await
        .unwrap();
    assert_eq!(reg.status(), StatusCode::CREATED);
    let c_login = client_no_cookies();
    for _ in 0..2 {
        let r = c_login
            .post(format!("{}/auth/login", app.base_url))
            .header("Origin", "http://localhost:5173")
            .header("X-Forwarded-For", "10.0.0.3")
            .json(&json!({"email": email, "password": pw}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }
    let l_over = c_login
        .post(format!("{}/auth/login", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "10.0.0.3")
        .json(&json!({"email": email, "password": pw}))
        .send()
        .await
        .unwrap();
    assert_eq!(l_over.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(l_over.headers().get("retry-after").is_some());

    // Refresh: below then exceed
    let re = unique_email("refrl");
    let ru = unique_username("refrl");
    let reg_r = client_no_cookies()
        .post(format!("{}/auth/register", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "10.0.0.4")
        .json(&json!({"email": re, "username": ru, "password": pw}))
        .send()
        .await
        .unwrap();
    assert_eq!(reg_r.status(), StatusCode::CREATED);
    let refresh_cookie = get_set_cookie_headers(&reg_r)
        .into_iter()
        .find(|c| c.starts_with("refresh_token="))
        .and_then(|c| cookie_value(&c, "refresh_token"))
        .unwrap();
    for _ in 0..2 {
        let r = client_no_cookies()
            .post(format!("{}/auth/refresh", app.base_url))
            .header("Origin", "http://localhost:5173")
            .header("X-Forwarded-For", "10.0.0.5")
            .header("Cookie", format!("refresh_token={refresh_cookie}"))
            .send()
            .await
            .unwrap();
        assert!(r.status() == StatusCode::OK || r.status() == StatusCode::UNAUTHORIZED);
    }
    let ref_over = client_no_cookies()
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "10.0.0.5")
        .header("Cookie", format!("refresh_token={refresh_cookie}"))
        .send()
        .await
        .unwrap();
    assert_eq!(ref_over.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(ref_over.headers().get("retry-after").is_some());

    // Logout/Logout-all: below then exceed
    let le = unique_email("lorl");
    let lu = unique_username("lorl");
    let reg_lo = client_no_cookies()
        .post(format!("{}/auth/register", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "10.0.0.6")
        .json(&json!({"email": le, "username": lu, "password": pw}))
        .send()
        .await
        .unwrap();
    let regb: Value = reg_lo.json().await.unwrap();
    let token = regb["access_token"].as_str().unwrap().to_string();
    for _ in 0..2 {
        let r = client_no_cookies()
            .post(format!("{}/auth/logout", app.base_url))
            .header("Origin", "http://localhost:5173")
            .header("X-Forwarded-For", "10.0.0.7")
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }
    let lo_over = client_no_cookies()
        .post(format!("{}/auth/logout", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "10.0.0.7")
        .send()
        .await
        .unwrap();
    assert_eq!(lo_over.status(), StatusCode::TOO_MANY_REQUESTS);

    for _ in 0..2 {
        let r = client_no_cookies()
            .post(format!("{}/auth/logout-all", app.base_url))
            .header("Origin", "http://localhost:5173")
            .header("X-Forwarded-For", "10.0.0.8")
            .bearer_auth(&token)
            .send()
            .await
            .unwrap();
        assert_ne!(r.status(), StatusCode::TOO_MANY_REQUESTS);
    }
    let la_over = client_no_cookies()
        .post(format!("{}/auth/logout-all", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "10.0.0.8")
        .bearer_auth(&token)
        .send()
        .await
        .unwrap();
    assert_eq!(la_over.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn rate_limiting_different_ips_are_independent() {
    let app = spawn_app_with_config(|c| {
        c.rate_limit.trust_proxy_headers = true;
        c.rate_limit.login = RateLimitRule {
            max_requests: 1,
            window: Duration::from_secs(60),
        };
        c.rate_limit.login_failure = RateLimitRule {
            max_requests: 100,
            window: Duration::from_secs(900),
        };
    })
    .await;
    let pw = "Password123!";
    let email = unique_email("ip");
    let username = unique_username("ip");
    let setup = client();
    assert_eq!(
        register(&app, &setup, &email, &username, pw).await.status(),
        StatusCode::CREATED
    );

    // Different IPs should have independent limits
    let c = client_no_cookies();
    let r1 = c
        .post(format!("{}/auth/login", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "198.51.100.1")
        .json(&json!({"email":email,"password":pw}))
        .send()
        .await
        .unwrap();
    let r2 = c
        .post(format!("{}/auth/login", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "198.51.100.2")
        .json(&json!({"email":email,"password":pw}))
        .send()
        .await
        .unwrap();
    assert_eq!(r1.status(), StatusCode::OK);
    assert_eq!(r2.status(), StatusCode::OK);
    let r1b = c
        .post(format!("{}/auth/login", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "198.51.100.1")
        .json(&json!({"email":email,"password":pw}))
        .send()
        .await
        .unwrap();
    assert_eq!(r1b.status(), StatusCode::TOO_MANY_REQUESTS);
}

#[tokio::test]
async fn rate_limiting_concurrent_requests_do_not_exceed_limit() {
    let app = spawn_app_with_config(|c| {
        c.rate_limit.refresh = RateLimitRule {
            max_requests: 2,
            window: Duration::from_secs(60),
        };
    })
    .await;
    let pw = "Password123!";
    let c = client();
    let re = unique_email("conc");
    let ru = unique_username("conc");
    assert_eq!(
        register(&app, &c, &re, &ru, pw).await.status(),
        StatusCode::CREATED
    );
    let mut handles = Vec::new();
    for _ in 0..6 {
        let c2 = c.clone();
        let url = format!("{}/auth/refresh", app.base_url);
        handles.push(tokio::spawn(async move {
            c2.post(url)
                .header("Origin", "http://localhost:5173")
                .send()
                .await
                .unwrap()
                .status()
        }));
    }
    let mut ok = 0;
    let mut limited = 0;
    for h in handles {
        let s = h.await.unwrap();
        if s == StatusCode::TOO_MANY_REQUESTS {
            limited += 1;
        } else {
            ok += 1;
        }
    }
    assert!(ok <= 2, "ok={ok} limited={limited}");
    assert!(limited >= 4);
}
#[tokio::test]
async fn rate_limiting_login_failures_per_account_and_window_expiry() {
    let app = spawn_app_with_config(|c| {
        c.rate_limit.trust_proxy_headers = true;
        c.rate_limit.login = RateLimitRule {
            max_requests: 100,
            window: Duration::from_secs(60),
        };
        c.rate_limit.login_failure = RateLimitRule {
            max_requests: 2,
            window: Duration::from_secs(2),
        };
    })
    .await;
    let pw = "Password123!";
    let email = unique_email("acct");
    let username = unique_username("acct");
    let setup = client();
    assert_eq!(
        register(&app, &setup, &email, &username, pw).await.status(),
        StatusCode::CREATED
    );

    let c = client_no_cookies();
    for i in 0..2 {
        let r = c
            .post(format!("{}/auth/login", app.base_url))
            .header("Origin", "http://localhost:5173")
            .header("X-Forwarded-For", format!("203.0.113.{}", i + 1))
            .json(&json!({"email": email, "password": "wrong-password"}))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), StatusCode::UNAUTHORIZED);
    }
    let limited = c
        .post(format!("{}/auth/login", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "203.0.113.99")
        .json(&json!({"email": email, "password": "wrong-password"}))
        .send()
        .await
        .unwrap();
    assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);
    assert!(limited.headers().get("retry-after").is_some());
    let b: Value = limited.json().await.unwrap();
    assert_eq!(b["message"], "Too many requests. Please try again later.");

    // unknown email also limited with same generic body (no account existence leak)
    let unknown = unique_email("unknown");
    let c2 = client_no_cookies();
    for i in 0..2 {
        let _ = c2
            .post(format!("{}/auth/login", app.base_url))
            .header("Origin", "http://localhost:5173")
            .header("X-Forwarded-For", format!("198.51.100.{}", i + 1))
            .json(&json!({"email": unknown, "password": "wrong-password"}))
            .send()
            .await
            .unwrap();
    }
    let unknown_limited = c2
        .post(format!("{}/auth/login", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "198.51.100.99")
        .json(&json!({"email": unknown, "password": "wrong-password"}))
        .send()
        .await
        .unwrap();
    assert_eq!(unknown_limited.status(), StatusCode::TOO_MANY_REQUESTS);

    tokio::time::sleep(Duration::from_millis(2100)).await;
    let ok = c
        .post(format!("{}/auth/login", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("X-Forwarded-For", "203.0.113.200")
        .json(&json!({"email": email, "password": pw}))
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
}

#[tokio::test]
async fn refresh_token_cleanup_respects_retention_and_replay_detection() {
    let app = spawn_app().await;
    let c = client();
    let email = unique_email("cleanup");
    let username = unique_username("cleanup");
    let pw = "Password123!";

    let reg = register(&app, &c, &email, &username, pw).await;
    assert_eq!(reg.status(), StatusCode::CREATED);
    let set_cookies = get_set_cookie_headers(&reg);
    let old_refresh = set_cookies
        .iter()
        .find_map(|cookie| cookie_value(cookie, "refresh_token"))
        .expect("refresh cookie");

    // Rotate once: old becomes revoked/replaced, new is active.
    let refresh = c
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .send()
        .await
        .unwrap();
    assert_eq!(refresh.status(), StatusCode::OK);

    let family_id: Uuid =
        sqlx::query_scalar("SELECT family_id FROM refresh_tokens WHERE token_hash=$1")
            .bind(hash_token(&old_refresh))
            .fetch_one(&app.pool)
            .await
            .unwrap();

    // Mark rotated token as old revoked, but inside retention -> must be preserved.
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = NOW() - INTERVAL '5 days' WHERE family_id=$1 AND revoked_at IS NOT NULL",
    )
    .bind(family_id)
    .execute(&app.pool)
    .await
    .unwrap();

    let repo = rust_task_api::domains::auth::repository::UserRepository::new(app.pool.clone());
    let deleted_inside = repo.cleanup_refresh_tokens(30, 100).await.unwrap();
    assert_eq!(
        deleted_inside, 0,
        "revoked inside retention must be preserved"
    );

    // Replay detection must still work for retained revoked token.
    let replay = client_no_cookies()
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Cookie", format!("refresh_token={}", old_refresh))
        .send()
        .await
        .unwrap();
    assert_eq!(replay.status(), StatusCode::UNAUTHORIZED);

    // Family should be revoked by replay detection; move revoked_at outside retention and cleanup.
    sqlx::query(
        "UPDATE refresh_tokens SET revoked_at = NOW() - INTERVAL '40 days', expires_at = NOW() + INTERVAL '10 days' WHERE family_id=$1",
    )
    .bind(family_id)
    .execute(&app.pool)
    .await
    .unwrap();
    let deleted_outside = repo.cleanup_refresh_tokens(30, 100).await.unwrap();
    assert!(deleted_outside >= 1);
    let deleted_again = repo.cleanup_refresh_tokens(30, 100).await.unwrap();
    assert_eq!(deleted_again, 0);

    // Unexpired active token is never deleted.
    let c2 = client();
    let reg2 = register(
        &app,
        &c2,
        &unique_email("active"),
        &unique_username("active"),
        pw,
    )
    .await;
    assert_eq!(reg2.status(), StatusCode::CREATED);
    let active_hash: Vec<u8> = sqlx::query_scalar(
        "SELECT token_hash FROM refresh_tokens WHERE revoked_at IS NULL AND replaced_by IS NULL ORDER BY id DESC LIMIT 1",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    let _ = repo.cleanup_refresh_tokens(0, 100).await.unwrap();
    let still_there: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM refresh_tokens WHERE token_hash=$1)")
            .bind(active_hash)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(still_there, "active unexpired token must never be deleted");
}

#[tokio::test]
async fn refresh_token_cleanup_respects_batch_limit_and_is_idempotent() {
    let app = spawn_app().await;
    let user_id: i32 = sqlx::query_scalar(
        "INSERT INTO users (username, email, password_hash) VALUES ($1,$2,$3) RETURNING id",
    )
    .bind(unique_username("batch"))
    .bind(unique_email("batch"))
    .bind("hash")
    .fetch_one(&app.pool)
    .await
    .unwrap();

    let old = Utc::now() - ChronoDuration::days(40);
    for i in 0..5u8 {
        sqlx::query(
            "INSERT INTO refresh_tokens (user_id, token_hash, family_id, created_at, expires_at) VALUES ($1,$2,$3,$4,$5)",
        )
        .bind(user_id)
        .bind(vec![i + 10; 32])
        .bind(Uuid::new_v4())
        .bind(old - ChronoDuration::days(1))
        .bind(old)
        .execute(&app.pool)
        .await
        .unwrap();
    }

    let repo = rust_task_api::domains::auth::repository::UserRepository::new(app.pool.clone());
    let d1 = repo.cleanup_refresh_tokens(30, 2).await.unwrap();
    let d2 = repo.cleanup_refresh_tokens(30, 2).await.unwrap();
    let d3 = repo.cleanup_refresh_tokens(30, 2).await.unwrap();
    let d4 = repo.cleanup_refresh_tokens(30, 2).await.unwrap();
    assert_eq!(d1, 2);
    assert_eq!(d2, 2);
    assert_eq!(d3, 1);
    assert_eq!(d4, 0);
    let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM refresh_tokens")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(count, 0);
}

#[tokio::test]
async fn jwt_validation_accepts_correct_secret_and_rejects_wrong_secret_algorithm_and_expired() {
    let app = spawn_app().await;
    let c = client();
    let email = unique_email("jwt");
    let username = unique_username("jwt");
    let pw = "Password123!";
    let reg = register(&app, &c, &email, &username, pw).await;
    assert_eq!(reg.status(), StatusCode::CREATED);
    let reg_body: Value = reg.json().await.unwrap();
    let user_id = reg_body["user"]["id"].as_i64().unwrap() as i32;
    let good_token = reg_body["access_token"].as_str().unwrap().to_string();

    let ok = client_no_cookies()
        .get(format!("{}/auth/me", app.base_url))
        .bearer_auth(&good_token)
        .send()
        .await
        .unwrap();
    assert_eq!(ok.status(), StatusCode::OK);

    let wrong_secret = signed_access_token(
        user_id,
        (Utc::now() + ChronoDuration::minutes(10)).timestamp() as usize,
        b"wrong-secret-that-is-still-long-enough-1234567890",
        jsonwebtoken::Algorithm::HS256,
    );
    let wrong_secret_resp = client_no_cookies()
        .get(format!("{}/auth/me", app.base_url))
        .bearer_auth(wrong_secret)
        .send()
        .await
        .unwrap();
    assert_eq!(wrong_secret_resp.status(), StatusCode::UNAUTHORIZED);

    let wrong_alg = signed_access_token(
        user_id,
        (Utc::now() + ChronoDuration::minutes(10)).timestamp() as usize,
        b"test-secret-key-for-integration-tests-1234567890",
        jsonwebtoken::Algorithm::HS384,
    );
    let wrong_alg_resp = client_no_cookies()
        .get(format!("{}/auth/me", app.base_url))
        .bearer_auth(wrong_alg)
        .send()
        .await
        .unwrap();
    assert_eq!(wrong_alg_resp.status(), StatusCode::UNAUTHORIZED);

    let expired = expired_access_token(user_id);
    let expired_resp = client_no_cookies()
        .get(format!("{}/auth/me", app.base_url))
        .bearer_auth(expired)
        .send()
        .await
        .unwrap();
    assert_eq!(expired_resp.status(), StatusCode::UNAUTHORIZED);

    // Malformed token is rejected by validation.
    let malformed_resp = client_no_cookies()
        .get(format!("{}/auth/me", app.base_url))
        .bearer_auth("not.a.jwt")
        .send()
        .await
        .unwrap();
    assert_eq!(malformed_resp.status(), StatusCode::UNAUTHORIZED);

    // Refresh/auth flows remain functional after JWT validation checks.
    let refresh = c
        .post(format!("{}/auth/refresh", app.base_url))
        .header("Origin", "http://localhost:5173")
        .send()
        .await
        .unwrap();
    assert_eq!(refresh.status(), StatusCode::OK);
}

#[tokio::test]
async fn health_and_readiness_endpoints_are_public_and_report_status() {
    let app = spawn_app().await;
    let c = client_no_cookies();

    let health = c
        .get(format!("{}/health", app.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);
    let health_body: Value = health.json().await.unwrap();
    assert_eq!(health_body["status"], "ok");

    let ready = c
        .get(format!("{}/ready", app.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(ready.status(), StatusCode::OK);
    let ready_body: Value = ready.json().await.unwrap();
    assert_eq!(ready_body["status"], "ready");
    assert_eq!(ready_body["database"], "up");
}

#[tokio::test]
async fn readiness_reports_unavailable_when_database_is_down() {
    let app = spawn_app().await;
    let c = client_no_cookies();
    app.pool.close().await;

    let ready = c
        .get(format!("{}/ready", app.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(ready.status(), StatusCode::SERVICE_UNAVAILABLE);
    let body: Value = ready.json().await.unwrap();
    assert_eq!(body["status"], "not_ready");
    assert_eq!(body["database"], "down");
    let text = body.to_string().to_lowercase();
    assert!(!text.contains("password"));
    assert!(!text.contains("postgres://"));
}

#[tokio::test]
async fn security_headers_and_body_limit_are_applied() {
    let app = spawn_app().await;
    let c = client_no_cookies();

    let health = c
        .get(format!("{}/health", app.base_url))
        .send()
        .await
        .unwrap();
    assert_eq!(health.status(), StatusCode::OK);
    assert_eq!(
        health.headers().get("x-content-type-options").unwrap(),
        "nosniff"
    );
    assert_eq!(
        health.headers().get("referrer-policy").unwrap(),
        "strict-origin-when-cross-origin"
    );
    assert_eq!(health.headers().get("x-frame-options").unwrap(), "DENY");
    assert_eq!(
        health.headers().get("permissions-policy").unwrap(),
        "camera=(), microphone=(), geolocation=()"
    );

    let oversized = "a".repeat(70 * 1024);
    let res = c
        .post(format!("{}/auth/register", app.base_url))
        .header("Origin", "http://localhost:5173")
        .header("Content-Type", "application/json")
        .body(format!(
            "{{\"username\":\"u\",\"email\":\"e@example.com\",\"password\":\"{}\"}}",
            oversized
        ))
        .send()
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::PAYLOAD_TOO_LARGE);
}
