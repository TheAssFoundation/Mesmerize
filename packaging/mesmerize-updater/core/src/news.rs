// Part of Mesmerize. GPL-3.0-only. Written with AI assistance (Claude).
//! Arch News: which entries ask for something to be done by hand, and about what.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct News {
    pub title: String,
    pub link: String,
    pub when: i64,
    /// Installed programs the title is about; empty when it names none that could be recognised.
    pub about: Vec<String>,
}

fn part<'a>(s: &'a str, tag: &str) -> Option<&'a str> {
    let (_, r) = s.split_once(&format!("<{tag}>"))?;
    Some(r.split_once(&format!("</{tag}>"))?.0)
}

fn plain(s: &str) -> String {
    let s = s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&");
    s.chars().filter(|c| !c.is_control()).take(300).collect()
}

/// Entries that say something must be done by hand.
pub fn read(feed: &str) -> Vec<(String, String, i64, String)> {
    feed.split("<item>").skip(1).filter_map(|item| {
        let title = plain(part(item, "title")?);
        let link = part(item, "link")?.trim().to_string();
        let body = part(item, "description").unwrap_or("").to_lowercase();
        let when = DateTime::parse_from_rfc2822(part(item, "pubDate")?.trim()).ok()?.timestamp();
        let t = title.to_lowercase();
        let by_hand = ["intervention", "breaking change", "action required", "manual step"].iter().any(|w| t.contains(w))
            || body.contains("manual intervention is required") || body.contains("requires manual intervention");
        (by_hand && link.starts_with("https://archlinux.org/")).then_some((title, link, when, body))
    }).collect()
}

/// Names of packages in a title: a word counts when it is the name of a package this computer or Arch has.
pub fn names(title: &str, is_package: impl Fn(&str) -> bool) -> Vec<String> {
    // words of ordinary English that are package names as well
    const ENGLISH: [&str; 14] = ["update", "updates", "the", "for", "and", "all", "users", "which", "to", "of", "manual", "by", "service", "time"];
    let mut found: Vec<String> = title.to_lowercase().split(|c: char| !(c.is_ascii_alphanumeric() || "-_+.@".contains(c)))
        .filter(|w| w.len() > 1 && !ENGLISH.contains(w) && !w.starts_with(|c: char| c.is_ascii_digit()) && is_package(w)).map(String::from).collect();
    found.dedup();
    found
}

/// What matters here. An entry counts when it is about something installed and is newer than the last update, or is about
/// something in the waiting set and not older than 60 days (the news often comes days before the package does).
/// An entry that names nothing recognisable counts when it is newer: better one question too many.
pub fn relevant(entries: Vec<(String, String, i64, String)>, now: DateTime<Utc>, last_update: i64, done: &[String],
                installed: impl Fn(&str) -> bool, known: impl Fn(&str) -> bool, waiting: impl Fn(&str) -> bool) -> Vec<News> {
    entries.into_iter().filter_map(|(title, link, when, _)| {
        if done.contains(&link) || when < now.timestamp() - 60 * 86400 { return None }
        let named = names(&title, |w| installed(w) || known(w));
        let about: Vec<String> = named.iter().filter(|n| installed(n)).cloned().collect();
        let here = if named.is_empty() { when > last_update } else { about.iter().any(|n| waiting(n)) || (!about.is_empty() && when > last_update) };
        here.then_some(News { title, link, when, about })
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    const FEED: &str = include_str!("../../tests/arch-news-2027-01-01.xml");
    fn ask(now: &str, last: &str, have: &[&str], waiting: &[&str]) -> Vec<String> {
        let t = |s: &str| DateTime::parse_from_rfc3339(&format!("{s}T12:00:00Z")).unwrap().to_utc();
        relevant(read(FEED), t(now), t(last).timestamp(), &[], |n| have.contains(&n), |n| ["kea", "varnish", "mkinitcpio", "virtualbox-ext-vnc"].contains(&n), |n| waiting.contains(&n))
            .into_iter().map(|n| n.about.join(" ")).collect()
    }
    #[test]
    fn the_real_feed() {
        let found: Vec<_> = read(FEED).into_iter().map(|e| e.0).collect();
        assert_eq!(found.iter().filter(|t| t.contains("intervention")).count(), 3, "{found:#?}");
        assert!(found.iter().any(|t| t.contains("varnish")));
        assert!(!found.iter().any(|t| t.contains("Election") || t.contains("php") || t.contains("onboarding")));
    }
    #[test]
    fn only_what_is_about_this_computer() {
        assert_eq!(ask("2026-09-23", "2026-09-20", &["mkinitcpio"], &[]), ["mkinitcpio"]);
        assert!(ask("2026-09-23", "2026-09-20", &["foo"], &[]).is_empty());
        assert!(ask("2026-09-25", "2026-09-24", &["mkinitcpio"], &[]).is_empty(), "already updated since");
        assert_eq!(ask("2026-09-25", "2026-09-24", &["mkinitcpio"], &["mkinitcpio"]), ["mkinitcpio"], "the package came later than the news");
        assert!(ask("2027-01-01", "2026-12-31", &["mkinitcpio"], &["mkinitcpio"]).is_empty(), "too long ago");
    }
}
