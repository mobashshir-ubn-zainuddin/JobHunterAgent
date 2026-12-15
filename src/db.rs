use crate::model::{Listing, Preferences};
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{path::Path, time::Duration};

#[derive(Clone, Default, Serialize)]
pub struct Services {
    pub mailbox: bool,
    pub telegram: bool,
    pub whatsapp: bool,
    pub models: Vec<&'static str>,
    pub interval_minutes: u64,
}

pub fn open(path: &Path) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA foreign_keys=ON;")?;
    Ok(conn)
}

pub fn init(conn: &mut Connection) -> Result<()> {
    conn.execute_batch(
        "PRAGMA journal_mode=WAL;
        CREATE TABLE IF NOT EXISTS config(k TEXT PRIMARY KEY,v TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS jobs(
           id INTEGER PRIMARY KEY, identity TEXT UNIQUE NOT NULL,
           listing TEXT NOT NULL, source TEXT NOT NULL, added INTEGER DEFAULT (unixepoch()),
           demo INTEGER DEFAULT 0, saved INTEGER DEFAULT 0, state TEXT DEFAULT 'inbox',
           score INTEGER NOT NULL, note TEXT, provider TEXT
        );
        CREATE INDEX IF NOT EXISTS feed ON jobs(demo,state,added DESC);
        CREATE TABLE IF NOT EXISTS tasks(
           job INTEGER REFERENCES jobs(id), channel TEXT, status TEXT DEFAULT 'pending',
           attempts INTEGER DEFAULT 0, due INTEGER DEFAULT (unixepoch()), problem TEXT,
           PRIMARY KEY(job,channel)
        );
        CREATE INDEX IF NOT EXISTS queue ON tasks(status,due);",
    )?;
    let tx = conn.transaction()?;
    if get(&tx, "prefs")?.is_none() {
        let prefs = Preferences::default();
        set(&tx, "prefs", &serde_json::to_string(&prefs)?)?;
        set(&tx, "preview", "1")?;
        let demos: Vec<(i64, String, bool, Listing)> =
            serde_json::from_str(include_str!("../web/samples.json"))?;
        for (minutes, source, saved, listing) in demos {
            tx.execute(
                "INSERT INTO jobs(identity,listing,source,added,demo,score,saved)
              VALUES(?1,?2,?3,unixepoch()-?4*60,1,?5,?6)",
                params![
                    format!("sample:{minutes}"),
                    serde_json::to_string(&listing)?,
                    source,
                    minutes,
                    prefs.assess(&listing).score,
                    saved
                ],
            )?;
        }
    }
    tx.commit()?;
    Ok(())
}
pub fn get(db: &Connection, key: &str) -> Result<Option<String>> {
    Ok(db
        .query_row("SELECT v FROM config WHERE k=?1", [key], |row| row.get(0))
        .optional()?)
}
pub fn set(db: &Connection, key: &str, v: &str) -> Result<()> {
    db.execute(
        "INSERT INTO config(k,v) VALUES(?1,?2) ON CONFLICT(k) DO UPDATE SET v=excluded.v",
        [key, v],
    )?;
    Ok(())
}
pub fn preferences(db: &Connection) -> Result<Preferences> {
    Ok(serde_json::from_str(
        &get(db, "prefs")?.unwrap_or_default(),
    )?)
}
pub fn save_preferences(db: &mut Connection, p: &Preferences) -> Result<()> {
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    set(&tx, "prefs", &serde_json::to_string(p)?)?;
    {
        let mut query = tx.prepare("SELECT id, listing FROM jobs")?;
        let mut rows = query.query([])?;
        let mut update = tx.prepare("UPDATE jobs SET score=?1 WHERE id=?2")?;
        while let Some(row) = rows.next()? {
            let listing: Listing = serde_json::from_str(row.get_ref(1)?.as_str()?)?;
            update.execute(params![p.assess(&listing).score, row.get::<_, i64>(0)?])?;
        }
    }
    // Opting out cancels pending sends. Re-enabling never replays old jobs.
    tx.execute(
        "UPDATE tasks SET status='cancelled' WHERE status='pending' AND channel!='review'
       AND ((channel='telegram' AND NOT ?1) OR (channel='whatsapp' AND NOT ?2)
       OR job IN (SELECT id FROM jobs WHERE score<?3))",
        params![p.telegram, p.whatsapp, p.minimum],
    )?;
    tx.commit()?;
    Ok(())
}

pub fn add(db: &mut Connection, mut job: Listing, services: &Services) -> Result<Option<i64>> {
    let (source, identity) = job.prepare()?;
    let tx = db.transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)?;
    let prefs = preferences(&tx)?;
    let score = prefs.assess(&job).score;
    let changed = tx.execute(
        "INSERT INTO jobs(identity,listing,source,score) VALUES(?1,?2,?3,?4)
        ON CONFLICT(identity) DO NOTHING",
        params![identity, serde_json::to_string(&job)?, source, score],
    )?;
    if changed == 0 {
        return Ok(None);
    }
    let id = tx.last_insert_rowid();
    set(&tx, "preview", "0")?;
    for (channel, enabled) in [
        (
            "telegram",
            services.telegram && prefs.telegram && score >= prefs.minimum,
        ),
        (
            "whatsapp",
            services.whatsapp && prefs.whatsapp && score >= prefs.minimum,
        ),
        ("review", !services.models.is_empty()),
    ] {
        if enabled {
            tx.execute(
                "INSERT INTO tasks(job,channel) VALUES(?1,?2)",
                params![id, channel],
            )?;
        }
    }
    tx.commit()?;
    Ok(Some(id))
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Changes {
    pub saved: Option<bool>,
    pub state: Option<String>,
}
pub fn update(db: &mut Connection, id: i64, c: Changes) -> Result<bool> {
    let tx = db.transaction()?;
    let n = tx.execute(
        "UPDATE jobs SET state=coalesce(?1,state),saved=coalesce(?2,saved) WHERE id=?3",
        params![c.state, c.saved, id],
    )?;
    if matches!(c.state.as_deref(), Some("applied" | "archived")) {
        tx.execute("UPDATE tasks SET status='cancelled' WHERE job=?1 AND status='pending' AND channel!='review'",[id])?;
    }
    tx.commit()?;
    Ok(n > 0)
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Filter {
    pub view: String,
    pub source: String,
    pub q: String,
    pub sort: String,
    pub kind: String,
    pub remote: bool,
    pub threshold: u8,
    pub offset: u32,
}
pub fn feed(db: &Connection, f: Filter) -> Result<Value> {
    let prefs = preferences(db)?;
    let demo = get(db, "preview")?.as_deref() == Some("1");
    let counts=db.query_row("SELECT count(*) FILTER(WHERE state='inbox'),count(*) FILTER(WHERE saved AND state!='archived'),
        count(*) FILTER(WHERE state='applied'),count(*) FILTER(WHERE state='archived')
        FROM jobs WHERE demo=?1",[demo],|r|Ok(json!({"inbox":r.get::<_,i64>(0)?,"saved":r.get::<_,i64>(1)?,
        "applied":r.get::<_,i64>(2)?,"archived":r.get::<_,i64>(3)?})))?;
    let view = match f.view.as_str() {
        "saved" => "saved AND state!='archived'",
        "applied" => "state='applied'",
        "archived" => "state='archived'",
        _ => "state='inbox'",
    };
    let order = if f.sort == "match" {
        "score DESC,added DESC,id DESC"
    } else {
        "added DESC,id DESC"
    };
    let sql = format!(
        "FROM jobs WHERE demo=?1 AND {view}
        AND (?2='' OR source=?2)
        AND (?3='' OR instr(lower(json_extract(listing,'$.title','$.company','$.location','$.description','$.kind','$.salary')),lower(?3))>0)
        AND (?4='' OR json_extract(listing,'$.kind')=?4)
        AND (NOT ?5 OR instr(lower(json_extract(listing,'$.location')),'remote')>0)
        AND score>=?6"
    );
    let args = params![demo, f.source, f.q.trim(), f.kind, f.remote, f.threshold];
    let total: i64 = db.query_row(&format!("SELECT count(*) {sql}"), args, |r| r.get(0))?;
    let mut query = db.prepare(&format!(
        "SELECT id,listing,source,added,saved,state,note,provider {sql}
        ORDER BY {order} LIMIT 40 OFFSET {}",
        f.offset
    ))?;
    let mut rows = query.query(args)?;
    let mut results = vec![];
    while let Some(row) = rows.next()? {
        let j: Listing = serde_json::from_str(row.get_ref(1)?.as_str()?)?;
        results.push(json!({"id":row.get::<_,i64>(0)?,"job":j,"source":row.get::<_,String>(2)?,
            "added":row.get::<_,i64>(3)?,"saved":row.get::<_,bool>(4)?,"state":row.get::<_,String>(5)?,
            "note":row.get::<_,Option<String>>(6)?,"provider":row.get::<_,Option<String>>(7)?,"fit":prefs.assess(&j)}));
    }
    Ok(json!({"preview":demo,"counts":counts,"total":total,"items":results}))
}
pub fn activity(db: &Connection) -> Result<Value> {
    let mut query = db.prepare(
        "SELECT channel,status,count(*),max(problem) FROM tasks
        WHERE status!='cancelled' GROUP BY channel,status",
    )?;
    let rows = query.query_map([], |r| {
        Ok(
            json!({"channel":r.get::<_,String>(0)?,"status":r.get::<_,String>(1)?,
        "count":r.get::<_,i64>(2)?,"problem":r.get::<_,Option<String>>(3)?}),
        )
    })?;
    Ok(Value::Array(rows.collect::<rusqlite::Result<_>>()?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_dedup_queue_and_opt_out() -> Result<()> {
        let mut db = Connection::open_in_memory()?;
        init(&mut db)?;
        init(&mut db)?;
        assert_eq!(activity(&db)?, json!([]));
        let services = Services {
            telegram: true,
            whatsapp: true,
            ..Default::default()
        };
        let mut j = Listing {
            title: "Backend Engineer".into(),
            company: "Example".into(),
            location: "Remote".into(),
            url: "https://wellfound.com/jobs/12-one".into(),
            ..Default::default()
        };
        let id = add(&mut db, j.clone(), &services)?.unwrap();
        j.url = "https://wellfound.com/jobs/12-two".into();
        assert!(add(&mut db, j, &services)?.is_none());
        assert_eq!(feed(&db, Filter::default())?["total"], 1);
        assert_eq!(activity(&db)?.as_array().unwrap().len(), 2);
        save_preferences(
            &mut db,
            &Preferences {
                telegram: false,
                ..Default::default()
            },
        )?;
        assert_eq!(activity(&db)?[0]["channel"], "whatsapp");
        update(
            &mut db,
            id,
            Changes {
                state: Some("applied".into()),
                saved: Some(true),
            },
        )?;
        assert_eq!(activity(&db)?, json!([]));
        let feed = feed(&db, Filter::default())?;
        assert_eq!(feed["counts"]["saved"], 1);
        assert_eq!(feed["counts"]["applied"], 1);
        assert_eq!(feed["total"], 0);
        Ok(())
    }
}
