mod db;
mod mail;
mod model;
mod workers;

use anyhow::Result;
use axum::{
    Json, Router,
    extract::{DefaultBodyLimit, Path, Query, Request, State},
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
struct App {
    path: PathBuf,
    services: db::Services,
    report: Arc<Mutex<Value>>,
    sync: mpsc::SyncSender<()>,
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
    app: App,
    f: impl FnOnce(&mut Connection, App) -> Result<Value> + Send + 'static,
) -> Api {
    let value = tokio::task::spawn_blocking(move || f(&mut db::open(&app.path)?, app))
        .await
        .map_err(|_| internal())?
        .map_err(|_| internal())?;
    Ok(Json(value))
}
async fn jobs(State(app): State<App>, Query(filter): Query<Filter>) -> Api {
    run(app, move |conn, _| db::feed(conn, filter)).await
}
async fn preview_email(raw: axum::body::Bytes) -> Api {
    let jobs = tokio::task::spawn_blocking(move || mail::parse(&raw))
        .await
        .map_err(|_| error(StatusCode::BAD_REQUEST, "Unable to read this alert."))?;
    Ok(Json(json!({"jobs":jobs})))
}
async fn add(State(app): State<App>, Json(mut j): Json<Listing>) -> Api {
    j.prepare()
        .map_err(|e| error(StatusCode::BAD_REQUEST, &e.to_string()))?;
    run(app, move |db, app| {
        let id = db::add(db, j, &app.services)?;
        Ok(json!({"id":id,"duplicate":id.is_none()}))
    })
    .await
}
async fn update(State(app): State<App>, Path(id): Path<i64>, Json(changes): Json<Changes>) -> Api {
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
async fn prefs(State(app): State<App>, Json(p): Json<Preferences>) -> Api {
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
async fn status(State(app): State<App>) -> Api {
    run(app, |db, app| {
        Ok(
            json!({"preferences":db::preferences(db)?,"services":app.services,
        "sync":app.report.lock().unwrap().clone(),"tasks":db::activity(db)?}),
        )
    })
    .await
}
async fn exit_preview(State(app): State<App>) -> Api {
    run(app, |db, _| {
        db::set(db, "preview", "0")?;
        Ok(json!({"preview":false}))
    })
    .await
}
async fn sync(State(app): State<App>) -> Api {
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

fn start_sync(app: App, mailbox: mail::Mailbox, rx: mpsc::Receiver<()>) {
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
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    headers.insert(header::CONTENT_SECURITY_POLICY,"default-src 'self'; img-src 'self' data:; object-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'self'".parse().unwrap());
    headers.insert(header::REFERRER_POLICY, "no-referrer".parse().unwrap());
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    res
}
#[tokio::main(worker_threads = 2)]
async fn serve() -> Result<()> {
    let addr = "127.0.0.1:8787";
    let listener = tokio::net::TcpListener::bind(addr).await?;
    let path = PathBuf::from("data/jobs.sqlite3");
    std::fs::create_dir_all("data")?;
    db::init(&mut db::open(&path)?)?;
    let mut config = workers::Config::load()?;
    let (tx, rx) = mpsc::sync_channel(1);
    let app = App {
        path: path.clone(),
        services: config.services.clone(),
        sync: tx,
        report: Arc::new(Mutex::new(json!({"running":false}))),
    };
    if let Some(mailbox) = config.mail.take() {
        start_sync(app.clone(), mailbox, rx);
    }
    config.start_workers(path);
    println!("JobHunter is ready at http://{addr}");
    axum::serve(listener, routes(app))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}

fn routes(app: App) -> Router {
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
        let path = folder.join("jobs.sqlite3");
        db::init(&mut db::open(&path)?)?;
        let (sync, _) = mpsc::sync_channel(1);
        let app = App {
            path,
            services: db::Services::default(),
            report: Arc::new(Mutex::new(json!({"running":false}))),
            sync,
        };
        let server = tokio::spawn(async move { axum::serve(listener, routes(app)).await.unwrap() });
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert("host", "127.0.0.1:8787".parse()?);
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
        server.abort();
        Ok(())
    }
}
