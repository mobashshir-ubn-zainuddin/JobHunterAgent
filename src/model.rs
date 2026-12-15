use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use url::Url;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct Listing {
    pub title: String,
    pub company: String,
    pub location: String,
    pub kind: String,
    pub salary: String,
    pub description: String,
    pub url: String,
}

pub fn clean(text: &str, limit: usize) -> String {
    text.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(limit)
        .collect()
}

// Return a stable job URL. Never follow redirects or keep email tracking tokens.
pub fn canonical(input: &str) -> Option<(String, &'static str)> {
    let url = Url::parse(input.trim()).ok()?;
    if url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || input.len() > 4096
    {
        return None;
    }
    let host = url.domain()?;
    let on = |domain: &str| host == domain || host.ends_with(&format!(".{domain}"));
    let path = url.path().trim_end_matches('/');
    let numeric = |s: &str| (1..=20).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit());
    if on("linkedin.com") {
        let slug = path
            .strip_prefix("/comm")
            .unwrap_or(path)
            .strip_prefix("/jobs/view/")?;
        if slug.contains('/') {
            return None;
        }
        let id = slug.rsplit('-').next()?;
        if numeric(id) {
            return Some((
                format!("https://www.linkedin.com/jobs/view/{id}"),
                "LinkedIn",
            ));
        }
    }
    if on("wellfound.com") {
        let slug = path.strip_prefix("/jobs/")?;
        let id = slug.split('-').next()?;
        if numeric(id) && !slug.contains('/') && slug.len() < 300 {
            return Some((format!("https://wellfound.com/jobs/{slug}"), "Wellfound"));
        }
    }
    None
}

impl Listing {
    pub fn prepare(&mut self) -> Result<(String, String)> {
        self.title = clean(&self.title, 140);
        self.company = clean(&self.company, 100);
        self.location = clean(&self.location, 120);
        self.salary = clean(&self.salary, 80);
        self.kind = clean(&self.kind, 40);
        self.description = self.description.trim().chars().take(6000).collect();
        ensure!(
            !self.company.is_empty() && !self.title.is_empty(),
            "Enter a role and company."
        );
        if self.kind.is_empty() && self.title.to_lowercase().contains("intern") {
            self.kind = "Internship".into();
        }
        if let Some((url, source)) = canonical(&self.url) {
            self.url = url;
            let id = self
                .url
                .rsplit('/')
                .next()
                .unwrap()
                .split('-')
                .next()
                .unwrap();
            return Ok((source.to_string(), format!("{source}/{id}")));
        }
        let mut url = Url::parse(self.url.trim())
            .map_err(|_| anyhow::anyhow!("Enter a valid HTTPS job URL."))?;
        ensure!(
            url.scheme() == "https"
                && url.domain().is_some()
                && url.username().is_empty()
                && url.password().is_none()
                && self.url.len() <= 1500,
            "Use a public HTTPS URL without credentials."
        );
        url.set_fragment(None);
        self.url = url.into();
        Ok(("Manual".into(), self.url.clone()))
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub roles: String,
    pub skills: String,
    pub locations: String,
    pub minimum: u8,
    pub telegram: bool,
    pub whatsapp: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            roles: "Software Engineer, Backend, Full Stack, Full-Stack, Frontend, Developer".into(),
            skills: "Rust, TypeScript, React, PostgreSQL, Python, Go, Node.js, AWS, Docker".into(),
            locations: "Remote, Bengaluru, Bangalore, Hyderabad, India".into(),
            minimum: 70,
            telegram: true,
            whatsapp: true,
        }
    }
}
fn terms(s: &str) -> impl Iterator<Item = &str> {
    s.split(',').map(str::trim).filter(|v| !v.is_empty())
}
fn contains(text: &str, term: &str) -> bool {
    let needle = term.to_lowercase();
    text.match_indices(&needle).any(|(pos, _)| {
        !text[..pos].ends_with(char::is_alphanumeric)
            && !text[pos + needle.len()..].starts_with(char::is_alphanumeric)
    })
}
#[derive(Serialize, Debug)]
pub struct Fit {
    pub score: u8,
    pub skills: Vec<String>,
    pub reason: String,
}
impl Preferences {
    pub fn validate(&self) -> bool {
        self.minimum <= 100
            && [&self.roles, &self.locations, &self.skills]
                .iter()
                .all(|s| s.len() <= 500 && terms(s).count() <= 30)
    }
    pub fn assess(&self, job: &Listing) -> Fit {
        let title = job.title.to_lowercase();
        let location = job.location.to_lowercase();
        let text = format!("{title} {}", job.description.to_lowercase());
        let role = terms(&self.roles).find(|v| contains(&title, v));
        let place = terms(&self.locations).find(|v| contains(&location, v));
        let mut skills = Vec::<String>::new();
        for skill in terms(&self.skills).filter(|s| contains(&text, s)) {
            if !skills.iter().any(|s| s.eq_ignore_ascii_case(skill)) {
                skills.push(skill.into());
            }
        }
        let mut possible = 0;
        let mut points = 0;
        let mut reasons = Vec::new();
        if terms(&self.roles).next().is_some() {
            possible += 50;
            if let Some(r) = role {
                points += 50;
                reasons.push(format!("The title matches “{r}”."));
            }
        }
        if terms(&self.locations).next().is_some() {
            possible += 20;
            if let Some(p) = place {
                points += 20;
                reasons.push(format!("{p} fits your location preferences."));
            }
        }
        let count = terms(&self.skills).count().min(5);
        if let Some(credit) = (30 * skills.len().min(count)).checked_div(count) {
            possible += 30;
            points += credit;
            if !skills.is_empty() {
                reasons.push(format!("Skills in common include {}.", skills.join(", ")));
            }
        }
        if reasons.is_empty() {
            reasons.push("No preference matches found in the available details.".into());
        }
        Fit {
            score: (100 * points / possible.max(1)) as u8,
            skills,
            reason: reasons.join(" "),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn link_replay() {
        for (input, expected) in [
            (
                "https://www.linkedin.com/comm/jobs/view/345?trk=secret",
                "https://www.linkedin.com/jobs/view/345",
            ),
            (
                "https://in.linkedin.com/jobs/view/dev-at-acme-345/",
                "https://www.linkedin.com/jobs/view/345",
            ),
            (
                "https://wellfound.com/jobs/129-engineer?ref=email",
                "https://wellfound.com/jobs/129-engineer",
            ),
            ("https://wellfound.com.evil.com/jobs/1", ""),
            ("https://linkedin.com@evil.test/jobs/view/1", ""),
            ("https://linkedin.com/jobs/view/abc", ""),
            ("https://wellfound.com/jobs/123/test", ""),
            ("javascript:alert(1)", ""),
        ] {
            assert_eq!(canonical(input).map(|x| x.0).unwrap_or_default(), expected);
        }
    }
    #[test]
    fn scoring_is_bounded_and_whole_word() {
        let mut p = Preferences::default();
        let job = Listing {
            title: "Backend Engineer".into(),
            location: "Remote".into(),
            description: "Google trust Rust, React Node.js".into(),
            ..Default::default()
        };
        let fit = p.assess(&job);
        assert_eq!(fit.score, 88);
        assert_eq!(fit.skills, ["Rust", "React", "Node.js"]);
        p.roles.clear();
        p.skills.clear();
        assert_eq!(p.assess(&job).score, 100);
        p.locations.clear();
        assert_eq!(p.assess(&job).score, 0);
    }
}
