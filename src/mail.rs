use crate::{
    db,
    model::{Listing, canonical, clean},
};
use anyhow::{Result, anyhow, ensure};
use mailparse::{MailAddr, MailHeaderMap, ParsedMail, addrparse_header};
use rusqlite::Connection;
use scraper::{ElementRef, Html, Selector};
use std::{
    collections::HashMap,
    net::{TcpStream, ToSocketAddrs},
    time::Duration,
};

pub struct Mailbox {
    pub user: String,
    pub secret: String,
    pub host: String,
    pub folder: String,
}
pub const MAX_EMAIL: u32 = 2_000_000;

fn sender(mail: &ParsedMail<'_>) -> Option<&'static str> {
    let headers = mail.headers.get_all_headers("From");
    if headers.len() != 1 {
        return None;
    }
    let addresses = addrparse_header(headers[0]).ok()?;
    let [MailAddr::Single(address)] = addresses.as_slice() else {
        return None;
    };
    let domain = address.addr.rsplit('@').next()?.to_ascii_lowercase();
    for (suffix, source) in [("linkedin.com", "LinkedIn"), ("wellfound.com", "Wellfound")] {
        if domain == suffix || domain.ends_with(&format!(".{suffix}")) {
            return Some(source);
        }
    }
    None
}
fn extract(url: &str, lines: &[String], source: &str, found: &mut HashMap<String, Listing>) {
    let Some((url, site)) = canonical(url) else {
        return;
    };
    if source != site {
        return;
    }
    let mut text = lines.iter().map(|t| t.trim()).filter(|t| {
        t.len() > 1
            && t.len() <= 160
            && !t.starts_with("http")
            && !matches!(
                t.to_ascii_lowercase().as_str(),
                "view"
                    | "view job"
                    | "apply"
                    | "apply now"
                    | "easy apply"
                    | "view details"
                    | "new"
                    | "promoted"
            )
    });
    let Some(first) = text.next() else {
        return;
    };
    let (title, company) = first
        .split_once(" at ")
        .unwrap_or_else(|| (first, text.next().unwrap_or("Company unavailable")));
    let (company, location) = company
        .split_once(" · ")
        .unwrap_or_else(|| (company, text.next().unwrap_or("")));
    let job = Listing {
        title: clean(title, 140),
        company: clean(company, 100),
        location: clean(location, 120),
        url: url.clone(),
        ..Default::default()
    };
    if job.title.is_empty() || job.company.is_empty() {
        return;
    }
    // An email often links the same role from a logo, a heading and a button.
    if found.get(&url).is_none_or(|old| {
        old.company == "Company unavailable" || old.location.is_empty() && !job.location.is_empty()
    }) {
        found.insert(url, job);
    }
}
fn parts(mail: &ParsedMail<'_>, source: &str, found: &mut HashMap<String, Listing>) {
    for part in &mail.subparts {
        parts(part, source, found);
    }
    let kind = mail.ctype.mimetype.as_str();
    if !matches!(kind, "text/html" | "text/plain") {
        return;
    }
    let Ok(body) = mail.get_body() else {
        return;
    };
    if kind == "text/plain" {
        let lines: Vec<_> = body
            .lines()
            .map(|s| clean(s, 5000))
            .filter(|s| !s.is_empty())
            .collect();
        let mut start = 0;
        for (i, line) in lines.iter().enumerate() {
            if found.len() >= 60 {
                break;
            }
            if let Some((prefix, rest)) = line.split_once("https://") {
                let url = format!(
                    "https://{}",
                    rest.split_whitespace()
                        .next()
                        .unwrap_or("")
                        .trim_end_matches(['>', ')', ']'])
                );
                let title = prefix.trim_matches([' ', '<', '(', '[', ':']);
                let fields = if !title.is_empty()
                    && !matches!(title, "Apply" | "View job" | "View" | "Apply now")
                {
                    vec![title.to_string()]
                } else {
                    let begin = start.max(i.saturating_sub(3));
                    let offset = lines[begin..i]
                        .iter()
                        .rposition(|s| s.contains(" at "))
                        .unwrap_or(0);
                    lines[begin + offset..i].to_vec()
                };
                extract(&url, &fields, source, found);
                start = i + 1;
            }
        }
        return;
    }
    let html = Html::parse_document(&body);
    let selector = Selector::parse("a[href]").unwrap();
    for a in html.select(&selector).take(250) {
        let url = a.value().attr("href").unwrap_or_default();
        if canonical(url).is_none() {
            continue;
        }
        let own = clean(&a.text().collect::<Vec<_>>().join(" "), 160);
        if own.is_empty() {
            continue;
        }
        let mut fields = vec![own.clone()];
        for parent in a.ancestors().filter_map(ElementRef::wrap).take(7) {
            let chunks: Vec<_> = parent
                .text()
                .map(|s| clean(s, 180))
                .filter(|s| !s.is_empty())
                .take(18)
                .collect();
            if chunks.len() > 16 {
                break;
            }
            if let Some(i) = chunks.iter().position(|s| s == &own) {
                if chunks[i + 1..].iter().any(|s| s.contains(" · ")) || chunks.len() >= i + 3 {
                    fields = chunks[i..].to_vec();
                    break;
                }
                fields = chunks[i..].to_vec();
            }
        }
        extract(url, &fields, source, found);
        if found.len() >= 60 {
            break;
        }
    }
}
pub fn parse(raw: &[u8]) -> Vec<Listing> {
    let Ok(mail) = mailparse::parse_mail(raw) else {
        return vec![];
    };
    let Some(source) = sender(&mail) else {
        return vec![];
    };
    let mut found = HashMap::new();
    parts(&mail, source, &mut found);
    let mut list: Vec<_> = found.into_values().collect();
    list.sort_by(|a, b| a.url.cmp(&b.url));
    list.truncate(60);
    list
}

pub fn sync(
    cfg: &Mailbox,
    db: &mut Connection,
    services: &db::Services,
) -> Result<(usize, usize, usize)> {
    let timeout = Duration::from_secs(20);
    let stream = (cfg.host.as_str(), 993)
        .to_socket_addrs()?
        .find_map(|addr| TcpStream::connect_timeout(&addr, timeout).ok())
        .ok_or_else(|| anyhow!("connect"))?;
    stream.set_read_timeout(Some(timeout))?;
    stream.set_write_timeout(Some(timeout))?;
    let tls = native_tls::TlsConnector::new()?.connect(&cfg.host, stream)?;
    let mut client = imap::Client::new(tls);
    client.read_greeting()?;
    let mut session = client
        .login(&cfg.user, &cfg.secret)
        .map_err(|_| anyhow!("login"))?;
    let result = scan(&mut session, cfg, db, services);
    let _ = session.logout();
    result
}
fn scan<T: std::io::Read + std::io::Write>(
    session: &mut imap::Session<T>,
    cfg: &Mailbox,
    db: &mut Connection,
    services: &db::Services,
) -> Result<(usize, usize, usize)> {
    let info = session.examine(&cfg.folder)?;
    let key = format!(
        "uid:{}:{}:{}:{}",
        cfg.host,
        cfg.user,
        cfg.folder,
        info.uid_validity.unwrap_or(0)
    );
    let previous = db::get(db, &key)?.and_then(|s| s.parse::<u32>().ok());
    let mut uids = Vec::new();
    if info.exists > 0 {
        let range = previous
            .map(|n| format!("UID {}:* ", n.saturating_add(1)))
            .unwrap_or_default();
        uids = session
            .uid_search(format!(
                "{range}OR FROM \"linkedin.com\" FROM \"wellfound.com\""
            ))?
            .into_iter()
            .filter(|id| *id > previous.unwrap_or(0))
            .collect();
        uids.sort_unstable();
        if previous.is_none() {
            uids = uids.split_off(uids.len().saturating_sub(30));
        }
        uids.truncate(30);
    }
    let mut added = 0;
    let mut unmatched = 0;
    for &uid in &uids {
        let messages = session.uid_fetch(uid.to_string(), "(UID RFC822.SIZE)")?;
        let Some(meta) = messages.iter().next() else {
            continue;
        };
        ensure!(meta.uid == Some(uid));
        if meta.size.is_some_and(|n| n <= MAX_EMAIL) {
            let bodies =
                session.uid_fetch(uid.to_string(), format!("(UID BODY.PEEK[]<0.{MAX_EMAIL}>)"))?;
            let raw = bodies
                .iter()
                .next()
                .and_then(|m| m.body())
                .ok_or_else(|| anyhow!("missing body"))?;
            let parsed = parse(raw);
            if parsed.is_empty() {
                unmatched += 1;
            }
            for j in parsed {
                if db::add(db, j, services)?.is_some() {
                    added += 1;
                }
            }
        } else {
            unmatched += 1;
        }
        db::set(db, &key, &uid.to_string())?;
    }
    if previous.is_none() && uids.is_empty() {
        db::set(
            db,
            &key,
            &info.uid_next.unwrap_or(1).saturating_sub(1).to_string(),
        )?;
    }
    Ok((uids.len(), added, unmatched))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn replay_read_only_mailbox_and_cursor() -> Result<()> {
        use std::io::{BufRead, BufReader, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        let address = listener.local_addr()?;
        let server = std::thread::spawn(move || -> Result<Vec<String>> {
            let (mut socket, _) = listener.accept()?;
            socket.set_read_timeout(Some(Duration::from_secs(5)))?;
            let mut read = BufReader::new(socket.try_clone()?);
            let mut commands = vec![];
            let message = "From: news@wellfound.com\r\n\r\nBackend Intern at TestCo\r\nRemote\r\nhttps://wellfound.com/jobs/11-intern\r\n";
            let mailbox = "* 1 EXISTS\r\n* OK [UIDVALIDITY 99] stable\r\n";
            write!(socket, "* OK ready\r\n")?;
            for reply in [
                "".into(),
                mailbox.into(),
                "* SEARCH 42\r\n".into(),
                format!("* 1 FETCH (UID 42 RFC822.SIZE {})\r\n", message.len()),
                format!(
                    "* 1 FETCH (UID 42 BODY[]<0> {{{}}}\r\n{})\r\n",
                    message.len(),
                    message
                ),
                mailbox.into(),
                "* SEARCH 42\r\n".into(),
                "* BYE done\r\n".into(),
            ] {
                let mut line = String::new();
                ensure!(read.read_line(&mut line)? > 0);
                let (tag, command) = line.trim().split_once(' ').unwrap();
                commands.push(command.to_owned());
                write!(socket, "{reply}{tag} OK done\r\n")?;
            }
            Ok(commands)
        });
        let stream = TcpStream::connect(address)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        let mut client = imap::Client::new(stream);
        client.read_greeting()?;
        let mut session = client
            .login("test", "test")
            .map_err(|_| anyhow!("mock login"))?;
        let cfg = Mailbox {
            host: "test".into(),
            user: "test".into(),
            secret: String::new(),
            folder: "JobHunter".into(),
        };
        let mut store = Connection::open_in_memory()?;
        db::init(&mut store)?;
        let services = db::Services::default();
        assert_eq!(scan(&mut session, &cfg, &mut store, &services)?, (1, 1, 0));
        assert_eq!(scan(&mut session, &cfg, &mut store, &services)?, (0, 0, 0));
        session.logout()?;
        let commands = server.join().unwrap()?;
        assert_eq!(commands[1], "EXAMINE \"JobHunter\"");
        assert!(commands[4].contains("BODY.PEEK[]"));
        assert!(commands[6].contains("UID 43:*"));
        Ok(())
    }
    #[test]
    fn replay_multipart_html_alert() {
        let raw = concat!(
            "From: LinkedIn <jobalerts-noreply@linkedin.com>\r\n",
            "Content-Type: multipart/alternative; boundary=boundary\r\n\r\n",
            "--boundary\r\nContent-Type: text/html; charset=UTF-8\r\n\r\n",
            "<div><a href='https://www.linkedin.com/comm/jobs/view/425?token=x'>Rust Engineer</a>",
            "<p>Example · Remote</p><a href='https://www.linkedin.com/jobs/view/425'>View job</a></div>",
            "<a href='https://wellfound.com/jobs/12'>Unrelated</a>\r\n--boundary--\r\n"
        );
        let jobs = parse(raw.as_bytes());
        assert_eq!(jobs.len(), 1);
        assert_eq!(jobs[0].company, "Example");
        assert_eq!(jobs[0].location, "Remote");
        assert!(!jobs[0].url.contains("token"));
        assert!(parse(raw.replace("@linkedin.com", "@fakelinkedin.com").as_bytes()).is_empty());
    }
    #[test]
    fn replay_plain_alert() {
        let raw=b"From: alerts@jobs.wellfound.com\r\n\r\nBackend Intern at Example\r\nBengaluru\r\nhttps://wellfound.com/jobs/42-intern?r=x\r\n";
        let jobs = parse(raw);
        assert_eq!(jobs[0].title, "Backend Intern");
        assert_eq!(jobs[0].company, "Example");
        assert_eq!(jobs[0].location, "Bengaluru");
    }
}
