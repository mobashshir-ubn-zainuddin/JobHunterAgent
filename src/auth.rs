use crate::{Api, App, Workspace, db, error};
use axum::{
    Json,
    extract::{Request, State},
    http::{HeaderMap, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use reqwest::{Client, Method};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use uuid::Uuid;

pub type Problem = (StatusCode, Json<Value>);
pub fn denied() -> Problem {
    error(StatusCode::UNAUTHORIZED, "Please sign in again.")
}
pub fn unavailable() -> Problem {
    error(
        StatusCode::BAD_GATEWAY,
        "Account service unavailable. Please retry shortly.",
    )
}
const CALLBACK: &str = "http://127.0.0.1:8787/";
const COOKIE: &str = "jh_session";

#[derive(Clone)]
pub struct Login {
    pub id: String,
    pub email: String,
    pub token: String,
    expires: Instant,
}
impl Login {
    pub fn public(&self) -> Value {
        json!({"id":self.id,"email":self.email})
    }
}

#[derive(Clone)]
pub struct Auth {
    pub client: Client,
    base: String,
    key: String,
    sessions: Arc<Mutex<HashMap<String, Login>>>,
    attempts: Arc<Mutex<Vec<Instant>>>,
}

impl Auth {
    pub fn from_env() -> anyhow::Result<Self> {
        let url = std::env::var("SUPABASE_URL")?;
        let key = std::env::var("SUPABASE_PUBLISHABLE_KEY")?;
        let parsed = url::Url::parse(&url)?;
        anyhow::ensure!(
            parsed.scheme() == "https"
                && parsed.domain().is_some_and(|x| x.ends_with(".supabase.co"))
                && parsed.origin().ascii_serialization() == url
                && key.starts_with("sb_publishable_"),
            "Expected a Supabase project origin and publishable key"
        );
        Self::new(url, key)
    }
    pub fn new(base: String, key: String) -> anyhow::Result<Self> {
        Ok(Self {
            client: Client::builder()
                .no_proxy()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(Duration::from_secs(35))
                .connect_timeout(Duration::from_secs(10))
                .build()?,
            base,
            key,
            sessions: Default::default(),
            attempts: Default::default(),
        })
    }
    pub fn request(
        &self,
        method: Method,
        path: &str,
        login: Option<&Login>,
    ) -> reqwest::RequestBuilder {
        let req = self
            .client
            .request(method, format!("{}{}", self.base, path))
            .header("apikey", &self.key);
        if let Some(s) = login {
            req.bearer_auth(&s.token)
        } else {
            req
        }
    }
    fn throttle(&self) -> Result<(), Problem> {
        let mut times = self.attempts.lock().unwrap();
        times.retain(|t| t.elapsed() < Duration::from_secs(60));
        if times.len() >= 20 {
            return Err(limited());
        }
        times.push(Instant::now());
        Ok(())
    }
    async fn post(&self, path: &str, payload: Value) -> Result<Value, Problem> {
        self.throttle()?;
        let mut request = self.request(Method::POST, path, None);
        if path == "/auth/v1/signup" || path == "/auth/v1/resend" {
            request = request.query(&[("redirect_to", CALLBACK)]);
        }
        let res = request
            .json(&payload)
            .send()
            .await
            .map_err(|_| unavailable())?;
        if res.status() == 429 {
            return Err(limited());
        }
        if res.status().is_server_error() {
            return Err(unavailable());
        }
        if !res.status().is_success() {
            let message = if path.starts_with("/auth/v1/token") {
                "Check your email and password, and verify your address before signing in."
            } else if path == "/auth/v1/verify" {
                "This verification link expired or has already been used."
            } else {
                "Could not send confirmation. Check your address, password and email settings."
            };
            return Err(error(StatusCode::BAD_REQUEST, message));
        }
        res.json().await.map_err(|_| unavailable())
    }
    // Supabase verifies the JWT. Never derive ownership from request JSON, email
    // metadata, a decoded but unverified JWT, or an idempotency key.
    async fn check(&self, s: &Login) -> Result<(), Problem> {
        let res = self
            .request(Method::GET, "/auth/v1/user", Some(s))
            .send()
            .await
            .map_err(|_| unavailable())?;
        if res.status().is_server_error() || res.status() == 429 {
            return Err(unavailable());
        }
        if !res.status().is_success() {
            return Err(denied());
        }
        let user: Value = res.json().await.map_err(|_| unavailable())?;
        if user["id"] != s.id
            || user["email"]
                .as_str()
                .map(str::to_ascii_lowercase)
                .as_deref()
                != Some(&s.email)
            || user["email_confirmed_at"]
                .as_str()
                .is_none_or(str::is_empty)
            || user["is_anonymous"] == true
        {
            return Err(denied());
        }
        Ok(())
    }
    fn lookup(&self, sid: &str) -> Option<Login> {
        let mut map = self.sessions.lock().unwrap();
        map.retain(|_, v| v.expires > Instant::now());
        map.get(sid).cloned()
    }
    fn remove(&self, sid: &str) -> Option<Login> {
        self.sessions.lock().unwrap().remove(sid)
    }
    async fn revoke(&self, token: &str) {
        let _ = self
            .request(Method::POST, "/auth/v1/logout?scope=local", None)
            .bearer_auth(token)
            .timeout(Duration::from_secs(5))
            .send()
            .await;
    }
}
fn limited() -> Problem {
    error(
        StatusCode::TOO_MANY_REQUESTS,
        "Too many attempts. Wait a minute and retry.",
    )
}
fn sid(h: &HeaderMap) -> &str {
    h.get(header::COOKIE)
        .and_then(|s| s.to_str().ok())
        .and_then(|s| {
            s.split(';')
                .find_map(|kv| kv.trim().strip_prefix("jh_session="))
        })
        .unwrap_or_default()
}
fn address(raw: &str) -> Result<String, Problem> {
    let email = raw.trim().to_ascii_lowercase();
    if email.strip_suffix("@gmail.com").is_some_and(|local| {
        !local.is_empty()
            && local.len() <= 64
            && local
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".+_-".contains(&c))
    }) {
        Ok(email)
    } else {
        Err(error(
            StatusCode::BAD_REQUEST,
            "Enter a valid @gmail.com address.",
        ))
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credentials {
    email: String,
    password: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Address {
    email: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Verification {
    token_hash: String,
}

pub async fn signup(State(app): State<App>, Json(c): Json<Credentials>) -> Api {
    let email = address(&c.email)?;
    if c.password.chars().count() < 10 || c.password.len() > 72 {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Use at least 10 characters and at most 72 UTF-8 bytes for your JobHunter password.",
        ));
    }
    let response = app
        .auth
        .post(
            "/auth/v1/signup",
            json!({"email":email,"password":c.password}),
        )
        .await?;
    if let Some(token) = response["access_token"].as_str() {
        app.auth.revoke(token).await;
        return Err(error(
            StatusCode::SERVICE_UNAVAILABLE,
            "Enable email confirmation on the authentication server.",
        ));
    }
    Ok(Json(json!({"verification_required":true})))
}
pub async fn resend(State(app): State<App>, Json(c): Json<Address>) -> Api {
    app.auth
        .post(
            "/auth/v1/resend",
            json!({"type":"signup","email":address(&c.email)?}),
        )
        .await?;
    Ok(Json(json!({"verification_required":true})))
}
pub async fn verify(State(app): State<App>, Json(v): Json<Verification>) -> Api {
    if !(16..=256).contains(&v.token_hash.len()) {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid confirmation link."));
    }
    let verified = app
        .auth
        .post(
            "/auth/v1/verify",
            json!({"type":"email","token_hash":v.token_hash}),
        )
        .await?;
    if let Some(token) = verified["access_token"].as_str() {
        app.auth.revoke(token).await;
    }
    Ok(Json(json!({"verified":true})))
}

pub async fn login(
    State(app): State<App>,
    h: HeaderMap,
    Json(c): Json<Credentials>,
) -> Result<Response, Problem> {
    let email = address(&c.email)?;
    let data = app
        .auth
        .post(
            "/auth/v1/token?grant_type=password",
            json!({"email":email,"password":c.password}),
        )
        .await?;
    let id = Uuid::parse_str(data["user"]["id"].as_str().ok_or_else(denied)?)
        .map_err(|_| denied())?
        .to_string();
    let ttl = data["expires_in"].as_u64().unwrap_or(3600).min(3600);
    let account = Login {
        id,
        email,
        token: data["access_token"].as_str().ok_or_else(denied)?.into(),
        expires: Instant::now() + Duration::from_secs(ttl),
    };
    app.auth.check(&account).await?;
    let path = app.workspace(&account.id).path;
    tokio::task::spawn_blocking(move || db::init(&mut db::open(&path)?))
        .await
        .map_err(|_| crate::internal())?
        .map_err(|_| crate::internal())?;
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|_| unavailable())?;
    let handle = bytes.iter().map(|v| format!("{v:02x}")).collect::<String>();
    let mut sessions = app.auth.sessions.lock().unwrap();
    sessions.retain(|_, s| s.expires > Instant::now());
    sessions.remove(sid(&h));
    if sessions.len() >= 256 {
        return Err(limited());
    }
    let body = Json(json!({"user":account.public()}));
    sessions.insert(handle.clone(), account);
    let cookie = format!("{COOKIE}={handle}; Path=/; HttpOnly; SameSite=Strict");
    Ok(([(header::SET_COOKIE, cookie)], body).into_response())
}
pub async fn logout(State(app): State<App>, headers: HeaderMap) -> Response {
    if let Some(s) = app.auth.remove(sid(&headers)) {
        app.auth.revoke(&s.token).await;
    }
    (
        [(
            header::SET_COOKIE,
            "jh_session=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0",
        )],
        Json(json!({"signed_out":true})),
    )
        .into_response()
}

pub async fn guard(
    State(app): State<App>,
    mut req: Request,
    next: Next,
) -> Result<Response, Problem> {
    let handle = sid(req.headers()).to_owned();
    let account = app.auth.lookup(&handle).ok_or_else(denied)?;
    if req.uri().path() != "/api/auth/session"
        && req
            .headers()
            .get("x-jobhunter-account")
            .and_then(|v| v.to_str().ok())
            != Some(&account.id)
    {
        return Err(denied());
    }
    if let Err(e) = app.auth.check(&account).await {
        if e.0 == StatusCode::UNAUTHORIZED {
            app.auth.remove(&handle);
        }
        return Err(e);
    }
    if app.auth.lookup(&handle).is_none() {
        return Err(denied());
    }
    let space = app.workspace(&account.id);
    let account_id = account.id.clone();
    req.extensions_mut().insert::<Workspace>(space);
    req.extensions_mut().insert(account);
    let mut res = next.run(req).await;
    if app.auth.lookup(&handle).is_none() {
        return Err(denied());
    }
    res.headers_mut()
        .insert("x-jobhunter-account", account_id.parse().unwrap());
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn gmail_login_uses_exact_domain() {
        assert_eq!(address(" User@gmail.com ").unwrap(), "user@gmail.com");
        for invalid in [
            "user@gmail.com.test",
            "x@example.com",
            "@gmail.com",
            "a@b@gmail.com",
        ] {
            assert!(address(invalid).is_err());
        }
    }
}
