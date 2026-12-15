use crate::{
    Api, App, Workspace,
    auth::{Login, Problem, denied, unavailable},
    db, error,
};
use axum::{
    Extension, Json,
    body::Bytes,
    extract::State,
    http::{StatusCode, header},
    response::{IntoResponse, Response},
};
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::io::Cursor;

pub const LIMIT: usize = 5 * 1024 * 1024;
const PDF: &str = "application/pdf";
const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    full_name: String,
    college: String,
    graduation_year: i32,
    degree: String,
    branch: String,
    preferred_role: String,
    experience_months: i32,
}
impl Profile {
    fn validate(&mut self) -> Result<(), Problem> {
        for (value, limit) in [
            (&mut self.full_name, 100),
            (&mut self.college, 180),
            (&mut self.branch, 100),
            (&mut self.degree, 80),
            (&mut self.preferred_role, 120),
        ] {
            *value = value.trim().to_owned();
            if value.is_empty()
                || value.chars().count() > limit
                || value.chars().any(char::is_control)
            {
                return Err(error(
                    StatusCode::BAD_REQUEST,
                    "Fill in each profile field within its length limit.",
                ));
            }
        }
        if !(1950..=2100).contains(&self.graduation_year)
            || !(0..=960).contains(&self.experience_months)
            || self.preferred_role.split(',').count() > 30
        {
            return Err(error(
                StatusCode::BAD_REQUEST,
                "Check the graduation year, experience and preferred role.",
            ));
        }
        Ok(())
    }
}
async fn send(req: reqwest::RequestBuilder) -> Result<reqwest::Response, Problem> {
    let r = req.send().await.map_err(|_| unavailable())?;
    match r.status().as_u16() {
        200..=299 => Ok(r),
        401 | 403 => Err(denied()),
        404 => Err(error(StatusCode::NOT_FOUND, "File not found.")),
        _ => Err(unavailable()),
    }
}
pub async fn session(Extension(s): Extension<Login>) -> Json<Value> {
    Json(json!({"user":s.public()}))
}
pub async fn read(State(app): State<App>, Extension(s): Extension<Login>) -> Api {
    let res = send(
        app.auth
            .request(Method::POST, "/rest/v1/rpc/jh_account", Some(&s))
            .json(&json!({})),
    )
    .await?;
    let data: Value = res.json().await.map_err(|_| unavailable())?;
    if data["user_id"] != s.id || (!data["profile"].is_null() && data["profile"]["user_id"] != s.id)
    {
        return Err(denied());
    }
    Ok(Json(
        json!({"user":s.public(),"profile":data["profile"],"resume":data["resume"]}),
    ))
}
pub async fn save(
    State(app): State<App>,
    Extension(s): Extension<Login>,
    Extension(space): Extension<Workspace>,
    Json(mut p): Json<Profile>,
) -> Api {
    p.validate()?;
    let mut row = json!(p);
    row["user_id"] = json!(s.id);
    let res = send(
        app.auth
            .request(
                Method::POST,
                "/rest/v1/jh_profiles?on_conflict=user_id",
                Some(&s),
            )
            .header(
                "Prefer",
                "resolution=merge-duplicates,return=representation",
            )
            .json(&row),
    )
    .await?;
    let rows: Vec<Value> = res.json().await.map_err(|_| unavailable())?;
    if rows.len() != 1 || rows[0]["user_id"] != s.id {
        return Err(denied());
    }
    // Profile role seeds matching on the first save. Keep independently edited preferences.
    tokio::task::spawn_blocking(move || -> anyhow::Result<()> {
        let mut conn = db::open(&space.path)?;
        let last = db::get(&conn, "profile_role")?;
        let mut prefs = db::preferences(&conn)?;
        if last.as_ref().is_none_or(|old| *old == prefs.roles) && prefs.roles != p.preferred_role {
            prefs.roles = p.preferred_role.clone();
            db::save_preferences(&mut conn, &prefs)?;
        }
        db::set(&conn, "profile_role", &p.preferred_role)
    })
    .await
    .map_err(|_| crate::internal())?
    .map_err(|_| crate::internal())?;
    Ok(Json(json!({"user":s.public(),"profile":rows[0]})))
}

fn file_type(data: &[u8]) -> Option<(&'static str, &'static str)> {
    if data.len() > LIMIT {
        return None;
    }
    if data.starts_with(b"%PDF-")
        && data[data.len().saturating_sub(1024)..]
            .windows(5)
            .any(|s| s == b"%%EOF")
    {
        return Some((PDF, "resume.pdf"));
    }
    if !data.starts_with(b"PK\x03\x04") {
        return None;
    }
    let zip = zip::ZipArchive::new(Cursor::new(data)).ok()?;
    if zip.len() > 1500
        || zip.index_for_name("[Content_Types].xml").is_none()
        || zip.index_for_name("word/document.xml").is_none()
        || zip
            .file_names()
            .any(|n| n.to_ascii_lowercase().ends_with("vbaproject.bin"))
    {
        return None;
    }
    Some((DOCX, "resume.docx"))
}
fn invalid_file() -> Problem {
    error(
        StatusCode::BAD_REQUEST,
        "Choose a PDF or DOCX file up to 5 MiB.",
    )
}
fn path(s: &Login, download: bool) -> String {
    let prefix = if download { "authenticated/" } else { "" };
    format!("/storage/v1/object/{prefix}jobhunter-resumes/{}/cv", s.id)
}
pub async fn upload(State(app): State<App>, Extension(s): Extension<Login>, bytes: Bytes) -> Api {
    let (mime, _) = file_type(&bytes).ok_or_else(invalid_file)?;
    let size = bytes.len();
    send(
        app.auth
            .request(Method::POST, &path(&s, false), Some(&s))
            .header(header::CONTENT_TYPE, mime)
            .header("x-upsert", "true")
            .header("cache-control", "max-age=0")
            .body(bytes),
    )
    .await?;
    Ok(Json(json!({"mime":mime,"size":size})))
}
pub async fn download(
    State(app): State<App>,
    Extension(s): Extension<Login>,
) -> Result<Response, Problem> {
    let mut res = send(app.auth.request(Method::GET, &path(&s, true), Some(&s))).await?;
    let mut data = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|_| unavailable())? {
        if data.len() + chunk.len() > LIMIT {
            return Err(invalid_file());
        }
        data.extend_from_slice(&chunk);
    }
    let (mime, name) = file_type(&data).ok_or_else(invalid_file)?;
    Ok((
        [
            (header::CONTENT_TYPE, mime.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        data,
    )
        .into_response())
}
pub async fn remove(State(app): State<App>, Extension(s): Extension<Login>) -> Api {
    send(
        app.auth
            .request(
                Method::DELETE,
                "/storage/v1/object/jobhunter-resumes",
                Some(&s),
            )
            .json(&json!({"prefixes":[format!("{}/cv",s.id)]})),
    )
    .await?;
    Ok(Json(json!({"removed":true})))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resume_formats() {
        use std::io::Write;
        assert!(file_type(b"not a resume").is_none());
        assert!(file_type(b"%PDF-broken").is_none());
        assert_eq!(file_type(b"%PDF-1.7\n%%EOF").unwrap().0, PDF);
        assert!(file_type(&vec![0; LIMIT + 1]).is_none());
        let mut buf = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for name in ["[Content_Types].xml", "word/document.xml"] {
            buf.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            buf.write_all(b"<document/>").unwrap();
        }
        assert_eq!(
            file_type(&buf.finish().unwrap().into_inner()).unwrap().0,
            DOCX
        );
    }
}
