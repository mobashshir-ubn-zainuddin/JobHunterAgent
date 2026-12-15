mod auth;
mod db;
mod mail;
mod model;
mod profile;
mod workers;

use anyhow::Result;
use axum::{
    Extension, Json, Router,
    extract::{DefaultBodyLimit, Path, Query, Request},
    http::{StatusCode, header},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, patch, post},
};
use db::{Changes, Filter};
use model::{Listing, Preferences};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Clone)]
struct Workspace {
    path: PathBuf,
    services: db::Services,
    report: Arc<Mutex<Value>>,
    sync: mpsc::SyncSender<()>,
}

#[derive(Clone)]
struct App {
    auth: auth::Auth,
    root: PathBuf,
    owner: Option<(String, Workspace)>,
}
impl App {
    fn workspace(&self, id: &str) -> Workspace {
        if let Some((uid, workspace)) = &self.owner
            && uid == id
        {
            return workspace.clone();
        }
        let (sync, _) = mpsc::sync_channel(1);
        Workspace {
            path: self.root.join(format!("{id}.sqlite3")),
            services: db::Services::default(),
            sync,
            report: Arc::new(Mutex::new(json!({"running":false}))),
        }
    }
}
type Api = Result<Json<Value>, (StatusCode, Json<Value>)>;
fn error(code: StatusCode, reason: &str) -> (StatusCode, Json<Value>) {
    (code, Json(json!({"error":reason})))
}
fn internal() -> (StatusCode, Json<Value>) {
    error(
        StatusCode::INTERNAL_SERVER_ERROR,
        "Local storage unavailable. Check disk space and retry.",
    )
}
async fn run(
    app: Workspace,
    f: impl FnOnce(&mut Connection, Workspace) -> Result<Value> + Send + 'static,
) -> Api {
    let value = tokio::task::spawn_blocking(move || f(&mut db::open(&app.path)?, app))
        .await
        .map_err(|_| internal())?
        .map_err(|_| internal())?;
    Ok(Json(value))
}
async fn jobs(Extension(app): Extension<Workspace>, Query(filter): Query<Filter>) -> Api {
    run(app, move |conn, _| db::feed(conn, filter)).await
}
async fn preview_email(raw: axum::body::Bytes) -> Api {
    let jobs = tokio::task::spawn_blocking(move || mail::parse(&raw))
        .await
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Unable to read this alert."))?;
    Ok(Json(json!({"jobs":jobs})))
}
async fn add(Extension(app): Extension<Workspace>, Json(mut j): Json<Listing>) -> Api {
    j.prepare()
        .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?;
    run(app, move |db, app| {
        let id = db::add(db, j, &app.services)?;
        Ok(json!({"id":id,"duplicate":id.is_none()}))
    })
    .await
}
async fn update(
    Extension(app): Extension<Workspace>,
    Path(id): Path<i64>,
    Json(changes): Json<Changes>,
) -> Api {
    if (changes.state.is_none() && changes.saved.is_none())
        || !matches!(
            changes.state.as_deref(),
            None | Some("inbox" | "applied" | "archived")
        )
    {
        return Err(error(StatusCode::BAD_REQUEST, "Invalid job update."));
    }
    let result = run(app, move |db, _| {
        Ok(json!({"updated":db::update(db,id,changes)?}))
    })
    .await?;
    if result.0["updated"] != true {
        return Err(error(StatusCode::NOT_FOUND, "Job not found."));
    }
    Ok(result)
}
async fn prefs(Extension(app): Extension<Workspace>, Json(p): Json<Preferences>) -> Api {
    if !p.validate() {
        return Err(error(
            StatusCode::BAD_REQUEST,
            "Use up to 30 terms and 500 bytes per field, and a score from 0 to 100.",
        ));
    }
    run(app, move |db, _| {
        db::save_preferences(db, &p)?;
        Ok(json!(p))
    })
    .await
}
async fn status(Extension(app): Extension<Workspace>) -> Api {
    run(app, |db, app| {
        Ok(
            json!({"preferences":db::preferences(db)?,"services":app.services,
        "sync":app.report.lock().unwrap().clone(),"tasks":db::activity(db)?}),
        )
    })
    .await
}
async fn exit_preview(Extension(app): Extension<Workspace>) -> Api {
    run(app, |db, _| {
        db::set(db, "preview", "0")?;
        Ok(json!({"preview":false}))
    })
    .await
}
async fn sync(Extension(app): Extension<Workspace>) -> Api {
    if !app.services.mailbox {
        return Err(error(
            StatusCode::CONFLICT,
            "Configure your alert inbox first.",
        ));
    }
    if app.report.lock().unwrap()["running"] != true {
        let _ = app.sync.try_send(());
    }
    Ok(Json(json!({"queued":true})))
}

fn start_sync(app: Workspace, mailbox: mail::Mailbox, rx: mpsc::Receiver<()>) {
    std::thread::spawn(move || {
        loop {
            *app.report.lock().unwrap() = json!({"running":true});
            let result =
                db::open(&app.path).and_then(|mut db| mail::sync(&mailbox, &mut db, &app.services));
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            *app.report.lock().unwrap() = match result {
                Ok((scanned, added, unmatched)) => {
                    json!({"running":false,"time":now,"scanned":scanned,"added":added,"unmatched":unmatched})
                }
                Err(_) => {
                    json!({"running":false,"time":now,"error":"Sync failed. Check your IMAP host, folder, app password and connection."})
                }
            };
            if rx.recv_timeout(Duration::from_secs(app.services.interval_minutes * 60))
                == Err(mpsc::RecvTimeoutError::Disconnected)
            {
                break;
            }
        }
    });
}

async fn protect(req: Request, next: Next) -> Response {
    let headers = req.headers();
    let host = headers
        .get(header::HOST)
        .and_then(|s| s.to_str().ok())
        .unwrap_or_default();
    if !matches!(host, "127.0.0.1:8787" | "localhost:8787")
        || headers
            .get(header::ORIGIN)
            .is_some_and(|v| v != format!("http://{host}").as_str())
        || (req.method() != "GET" && headers.get("x-jobhunter").is_none_or(|v| v != "1"))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let mut res = next.run(req).await;
    let headers = res.headers_mut();
    headers.insert(header::CACHE_CONTROL, "private, no-store".parse().unwrap());
    headers.insert(header::CONTENT_SECURITY_POLICY,"default-src 'self'; img-src 'self' data:; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'".parse().unwrap());
    headers.insert(header::VARY, "Cookie, X-JobHunter-Account".parse().unwrap());
    headers.insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    res
}
#[tokio::main(worker_threads = 2)]
async fn serve() -> Result<()> {
    let addr = "127.0.0.1:8787";
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let root = PathBuf::from("data/accounts");
    std::fs::create_dir_all(&root)?;
    let auth = auth::Auth::from_env()?;
    // Shared credentials must never deliver another account's jobs to the local operator.
    let owner = if let Ok(id) = std::env::var("JOBHUNTER_OWNER_ID")
        && !id.trim().is_empty()
    {
        let uid = uuid::Uuid::parse_str(id.trim())?.to_string();
        let path = root.join(format!("{uid}.sqlite3"));
        db::init(&mut db::open(&path)?)?;
        let mut config = workers::Config::load()?;
        let (sync, rx) = mpsc::sync_channel(1);
        let space = Workspace {
            path: path.clone(),
            services: config.services.clone(),
            sync,
            report: Arc::new(Mutex::new(json!({"running":false}))),
        };
        if let Some(mailbox) = config.mail.take() {
            start_sync(space.clone(), mailbox, rx);
        }
        config.start_workers(path);
        Some((uid, space))
    } else {
        None
    };
    let app = App { auth, root, owner };
    println!("JobHunter is ready at http://{addr}");
    axum::serve(listener, routes(app))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

fn routes(app: App) -> Router {
    let private = Router::new()
        .route("/api/auth/session", get(profile::session))
        .route("/api/profile", get(profile::read).put(profile::save))
        .route("/api/jobs", get(jobs).post(add))
        .route("/api/jobs/{id}", patch(update))
        .route("/api/status", get(status))
        .route("/api/preferences", axum::routing::put(prefs))
        .route("/api/preview/exit", post(exit_preview))
        .route("/api/sync", post(sync))
        .layer(DefaultBodyLimit::max(32768))
        .route(
            "/api/email/preview",
            post(preview_email).layer(DefaultBodyLimit::max(mail::MAX_EMAIL as usize)),
        )
        .route(
            "/api/resume",
            get(profile::download)
                .put(profile::upload)
                .delete(profile::remove)
                .layer(DefaultBodyLimit::max(profile::LIMIT)),
        )
        .layer(middleware::from_fn_with_state(app.clone(), auth::guard));
    Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../web/index.html")) }),
        )
        .route(
            "/app.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css")],
                    include_str!("../web/app.css"),
                )
            }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("../web/app.js"),
                )
            }),
        )
        .route(
            "/account.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript")],
                    include_str!("../web/account.js"),
                )
            }),
        )
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/signup", post(auth::signup))
        .route("/api/auth/resend", post(auth::resend))
        .route("/api/auth/verify", post(auth::verify))
        .route("/api/auth/logout", post(auth::logout))
        .layer(DefaultBodyLimit::max(4096))
        .merge(private)
        .layer(middleware::from_fn(protect))
        .with_state(app)
}

fn main() -> Result<()> {
    if std::path::Path::new(".env").exists() {
        dotenvy::from_path(".env").map_err(|_| {
            anyhow::anyhow!(
                "Cannot read .env. Check the file and quote values containing special characters."
            )
        })?;
    }
    serve()
}

#[cfg(test)]
mod tests {
    use super::*;
    async fn sign_in(
        client: &reqwest::Client,
        base: &str,
        email: &str,
    ) -> Result<(String, axum::http::HeaderMap)> {
        let res = client
            .post(format!("{base}/auth/login"))
            .header("x-jobhunter", "1")
            .header("Idempotency-Key", "sync-user")
            .json(&json!({"email":email,"password":"fixture-only"}))
            .send()
            .await?;
        let cookie = res.headers()["set-cookie"].to_str()?.to_owned();
        assert!(cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"));
        let body = res.json::<Value>().await?;
        assert!(body.get("access_token").is_none());
        assert_eq!(body["user"]["email"], email);
        let id = body["user"]["id"].as_str().unwrap().to_string();
        let mut h = HeaderMap::new();
        h.insert(header::HOST, "127.0.0.1:8787".parse()?);
        h.insert(header::COOKIE, cookie.split(';').next().unwrap().parse()?);
        h.insert("x-jobhunter-account", id.parse()?);
        Ok((id, h))
    }
    async fn fixture_auth() -> Result<(auth::Auth, tokio::task::JoinHandle<()>)> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let auth = auth::Auth::new(
            format!("http://{}", listener.local_addr()?),
            "mock".to_owned(),
        )?;
        fn user(alice: bool) -> Value {
            let (id, email) = if alice {
                ("11111111-1111-4111-8111-111111111111", "alice@gmail.com")
            } else {
                ("22222222-2222-4222-8222-222222222222", "bob@gmail.com")
            };
            json!({"id":id,"email":email,"email_confirmed_at":"2026-01-01"})
        }
        let mock = Router::new()
            .route(
                "/auth/v1/signup",
                post(|| async { Json(json!({"confirmation_sent_at":"fixture"})) }),
            )
            .route(
                "/auth/v1/resend",
                post(|Json(v): Json<Value>| async move {
                    assert_eq!(v["type"], "signup");
                    Json(json!({}))
                }),
            )
            .route(
                "/auth/v1/verify",
                post(|Json(v): Json<Value>| async move {
                    assert_eq!(v["type"], "email");
                    assert_eq!(v["token_hash"], "test-confirmation-hash");
                    Json(json!({"access_token":"confirmation-only"}))
                }),
            )
            .route(
                "/auth/v1/token",
                post(|Json(v): Json<Value>| async move {
                    if v["email"] == "unconfirmed@gmail.com" {
                        return Json(json!({"user":user(true),"access_token":"pending"}));
                    }
                    let alice = v["email"] == "alice@gmail.com";
                    Json(json!({"user":user(alice),"access_token":if alice{"a"}else{"b"}}))
                }),
            )
            .route(
                "/auth/v1/user",
                get(|h: HeaderMap| async move {
                    if h[header::AUTHORIZATION] == "Bearer pending" {
                        let mut pending = user(true);
                        pending["email"] = json!("unconfirmed@gmail.com");
                        pending["email_confirmed_at"] = Value::Null;
                        return Json(pending);
                    }
                    Json(user(h[header::AUTHORIZATION] == "Bearer a"))
                }),
            )
            .route(
                "/rest/v1/rpc/jh_account",
                post(|h: HeaderMap| async move {
                    let id = user(h[header::AUTHORIZATION] == "Bearer a")["id"].clone();
                    Json(json!({"user_id":id,"profile":{"user_id":id}}))
                }),
            )
            .route(
                "/rest/v1/jh_profiles",
                post(|h: HeaderMap, Json(row): Json<Value>| async move {
                    assert_eq!(
                        row["user_id"],
                        user(h[header::AUTHORIZATION] == "Bearer a")["id"]
                    );
                    assert_eq!(
                        h["prefer"],
                        "resolution=merge-duplicates,return=representation"
                    );
                    Json(json!([row]))
                }),
            )
            .route(
                "/storage/v1/object/jobhunter-resumes/{uid}/cv",
                post(
                    |h: HeaderMap, Path(uid): Path<String>, data: axum::body::Bytes| async move {
                        assert_eq!(uid, user(h[header::AUTHORIZATION] == "Bearer a")["id"]);
                        assert_eq!(h["x-upsert"], "true");
                        assert_eq!(h[header::CONTENT_TYPE], "application/pdf");
                        assert_eq!(data.as_ref(), b"%PDF-1.7\n%%EOF");
                        StatusCode::OK
                    },
                ),
            )
            .route(
                "/storage/v1/object/authenticated/jobhunter-resumes/{uid}/cv",
                get(|h: HeaderMap, Path(uid): Path<String>| async move {
                    assert_eq!(uid, user(h[header::AUTHORIZATION] == "Bearer a")["id"]);
                    "%PDF-1.7\n%%EOF"
                }),
            )
            .route(
                "/storage/v1/object/jobhunter-resumes",
                axum::routing::delete(|h: HeaderMap, Json(v): Json<Value>| async move {
                    let u = user(h[header::AUTHORIZATION] == "Bearer a");
                    assert_eq!(
                        v["prefixes"],
                        json!([format!("{}/cv", u["id"].as_str().unwrap())])
                    );
                    StatusCode::OK
                }),
            )
            .route("/auth/v1/logout", post(|| async { StatusCode::NO_CONTENT }));
        Ok((
            auth,
            tokio::spawn(async move { axum::serve(listener, mock).await.unwrap() }),
        ))
    }
    use axum::http::HeaderMap;
    #[tokio::test]
    async fn onboard_and_manage_private_resume() -> Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}/api", listener.local_addr()?);
        let root = PathBuf::from("target").join(format!(
            "registration-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        ));
        std::fs::create_dir_all(&root)?;
        let (auth, provider) = fixture_auth().await?;
        let service = routes(App {
            auth,
            root,
            owner: None,
        });
        let server = tokio::spawn(async move { axum::serve(listener, service).await.unwrap() });
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, "127.0.0.1:8787".parse()?);
        headers.insert("x-jobhunter", "1".parse()?);
        let anon = reqwest::Client::builder()
            .default_headers(headers)
            .no_proxy()
            .build()?;
        for (action, payload, status) in [
            (
                "signup",
                json!({"email":"alice@gmail.com","password":"fixture-only"}),
                200,
            ),
            ("resend", json!({"email":"alice@gmail.com"}), 200),
            (
                "login",
                json!({"email":"unconfirmed@gmail.com","password":"fixture-only"}),
                401,
            ),
            (
                "login",
                json!({"email":"wrong@gmail.com","password":"fixture-only"}),
                401,
            ),
            (
                "verify",
                json!({"token_hash":"test-confirmation-hash"}),
                200,
            ),
        ] {
            let res = anon
                .post(format!("{base}/auth/{action}"))
                .json(&payload)
                .send()
                .await?;
            assert_eq!(res.status(), status);
            assert!(!res.headers().contains_key(header::SET_COOKIE));
            assert!(res.json::<Value>().await?.get("access_token").is_none());
        }
        let (uid, mut h) = sign_in(&anon, &base, "alice@gmail.com").await?;
        h.insert("x-jobhunter", "1".parse()?);
        let c = reqwest::Client::builder()
            .default_headers(h)
            .no_proxy()
            .build()?;
        let profile = json!({"full_name":"Dev","college":"Test","degree":"BS","branch":"CS","graduation_year":2027,"preferred_role":"Rust Engineer","experience_months":0});
        let save = |data: Value| c.put(format!("{base}/profile")).json(&data).send();
        let mut forged = profile.clone();
        forged["user_id"] = json!(uid);
        assert_eq!(save(forged).await?.status(), 422);
        let mut invalid = profile.clone();
        invalid["experience_months"] = json!(-1);
        assert_eq!(save(invalid).await?.status(), 400);
        assert_eq!(
            save(profile).await?.json::<Value>().await?["profile"]["user_id"],
            uid
        );
        assert_eq!(
            c.get(format!("{base}/status"))
                .send()
                .await?
                .json::<Value>()
                .await?["preferences"]["roles"],
            "Rust Engineer"
        );
        let cv = format!("{base}/resume");
        assert_eq!(c.put(&cv).body("fake").send().await?.status(), 400);
        for _ in 0..2 {
            assert_eq!(
                c.put(&cv).body("%PDF-1.7\n%%EOF").send().await?.status(),
                200
            );
        }
        let file = c.get(&cv).send().await?;
        assert_eq!(
            file.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=\"resume.pdf\""
        );
        assert_eq!(file.text().await?, "%PDF-1.7\n%%EOF");
        assert_eq!(c.delete(&cv).send().await?.status(), 200);
        provider.abort();
        server.abort();
        Ok(())
    }
    #[tokio::test]
    async fn replay_http_contract() -> Result<()> {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let base = format!("http://{}/api", listener.local_addr()?);
        let folder = PathBuf::from("target").join(format!(
            "contract-{}-{}",
            std::process::id(),
            SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()
        ));
        std::fs::create_dir_all(&folder)?;
        let (auth, auth_server) = fixture_auth().await?;
        let app = App {
            auth,
            root: folder,
            owner: None,
        };
        let server = tokio::spawn(async move { axum::serve(listener, routes(app)).await.unwrap() });
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("host", "127.0.0.1:8787".parse()?);
        let anonymous = reqwest::Client::builder()
            .no_proxy()
            .default_headers(headers.clone())
            .build()?;
        assert_eq!(
            anonymous.get(format!("{base}/jobs")).send().await?.status(),
            401
        );
        let (alice, alice_headers) = sign_in(&anonymous, &base, "alice@gmail.com").await?;
        let (bob, bob_headers) = sign_in(&anonymous, &base, "bob@gmail.com").await?;
        assert_ne!(alice, bob);
        headers.extend(alice_headers);
        let client = reqwest::Client::builder()
            .no_proxy()
            .default_headers(headers)
            .build()?;
        let feed = format!("{base}/jobs");
        let status = client
            .get(format!("{base}/status"))
            .send()
            .await?
            .json::<Value>()
            .await?;
        assert_eq!(status["services"]["mailbox"], false);
        assert_eq!(
            client.post(&feed).json(&json!({})).send().await?.status(),
            403
        );
        assert_eq!(
            client
                .get(&feed)
                .header("Origin", "https://other.test")
                .send()
                .await?
                .status(),
            403
        );
        let mail=b"From: alerts@wellfound.com\r\n\r\nBackend Intern at Example\r\nRemote\r\nhttps://wellfound.com/jobs/33-example?token=omit\r\n";
        let parsed = client
            .post(format!("{base}/email/preview"))
            .header("x-jobhunter", "1")
            .body(mail.to_vec())
            .send()
            .await?
            .json::<Value>()
            .await?;
        assert_eq!(
            parsed["jobs"][0]["url"],
            "https://wellfound.com/jobs/33-example"
        );
        assert_eq!(
            client.get(&feed).send().await?.json::<Value>().await?["preview"],
            true
        );
        let insert = || {
            client
                .post(&feed)
                .header("x-jobhunter", "1")
                .json(&parsed["jobs"][0])
                .send()
        };
        let id = insert().await?.json::<Value>().await?["id"]
            .as_i64()
            .unwrap();
        assert_eq!(insert().await?.json::<Value>().await?["duplicate"], true);
        let page = client
            .get(format!(
                "{feed}?source=Wellfound&q=Example&remote=true&kind=Internship"
            ))
            .send()
            .await?
            .json::<Value>()
            .await?;
        assert_eq!(page["preview"], false);
        assert_eq!(page["total"], 1);
        let response = client
            .patch(format!("{feed}/{id}"))
            .header("x-jobhunter", "1")
            .json(&json!({"state":"applied","saved":true}))
            .send()
            .await?;
        assert_eq!(response.status(), 200);
        assert_eq!(
            client.get(&feed).send().await?.json::<Value>().await?["counts"]["applied"],
            1
        );
        // Same URL, same idempotency key, two distinct authenticated browsers.
        let bob_client = reqwest::Client::builder()
            .no_proxy()
            .default_headers(bob_headers)
            .build()?;
        for (browser, uid) in [(&client, &alice), (&bob_client, &bob)] {
            let res = browser
                .get(format!("{base}/profile"))
                .header("Idempotency-Key", "sync-user")
                .send()
                .await?;
            assert_eq!(res.headers()["cache-control"], "private, no-store");
            assert_eq!(res.json::<Value>().await?["user"]["id"], *uid);
        }
        assert_eq!(
            bob_client.get(&feed).send().await?.json::<Value>().await?["counts"]["applied"],
            0
        );
        assert_eq!(
            bob_client
                .patch(format!("{feed}/{id}"))
                .header("x-jobhunter", "1")
                .json(&json!({"state":"archived"}))
                .send()
                .await?
                .status(),
            404
        );
        assert_eq!(
            client
                .get(&feed)
                .header("x-jobhunter-account", &bob)
                .send()
                .await?
                .status(),
            401
        );
        assert_eq!(
            client
                .post(format!("{base}/auth/logout"))
                .header("x-jobhunter", "1")
                .send()
                .await?
                .status(),
            200
        );
        assert_eq!(client.get(&feed).send().await?.status(), 401);
        assert_eq!(bob_client.get(&feed).send().await?.status(), 200);
        auth_server.abort();
        server.abort();
        Ok(())
    }
}
