//! Update-Prüfung über GitHub-Releases. Der Launcher lädt und ersetzt sich bewusst
//! nicht selbst (das sieht für Virenscanner wie ein Dropper aus), sondern öffnet die
//! Release-Seite im Browser.

use std::time::Duration;

/// Repo mit den Releases. Muss öffentlich sein (oder ein öffentliches Release-Repo).
pub const REPO: &str = "nicolaj-svg/nicolaj-game-launcher";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub page: String,
    pub notes: String,
}

pub enum Check {
    UpToDate,
    Available(Release),
    Failed(String),
}

/// "v2.10.1" → [2, 10, 1]
pub fn parse_ver(s: &str) -> Vec<u64> {
    s.trim().trim_start_matches(['v', 'V']).split(['.', '-', '+']).map_while(|p| p.parse().ok()).collect()
}

pub fn is_newer(remote: &str, current: &str) -> bool {
    let (mut a, mut b) = (parse_ver(remote), parse_ver(current));
    let n = a.len().max(b.len());
    a.resize(n, 0);
    b.resize(n, 0);
    !a.is_empty() && a > b
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(120))).user_agent("nicolaj-launcher").build().into()
}

pub fn check(current: &str) -> Check {
    let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
    let r = agent().get(&url).header("Accept", "application/vnd.github+json").call();
    let text = match r {
        Ok(mut resp) => match resp.body_mut().read_to_string() {
            Ok(t) => t,
            Err(e) => return Check::Failed(e.to_string()),
        },
        Err(ureq::Error::StatusCode(404)) => return Check::Failed("Keine Releases gefunden (Repo privat?)".into()),
        Err(e) => return Check::Failed(e.to_string()),
    };
    let Ok(j) = serde_json::from_str::<serde_json::Value>(&text) else { return Check::Failed("Antwort unlesbar".into()) };
    let tag = j.get("tag_name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if !is_newer(&tag, current) {
        return Check::UpToDate;
    }
    let has_exe = j
        .get("assets")
        .and_then(|a| a.as_array())
        .is_some_and(|a| a.iter().any(|x| x.get("name").and_then(|n| n.as_str()).is_some_and(|n| n.to_lowercase().ends_with(".exe"))));
    if !has_exe {
        return Check::Failed("Release ohne exe".into());
    }
    let page = j.get("html_url").and_then(|v| v.as_str()).map(String::from).unwrap_or_else(|| format!("https://github.com/{REPO}/releases/latest"));
    Check::Available(Release {
        version: tag.trim_start_matches('v').to_string(),
        page,
        notes: j.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string(),
    })
}

/// Reste eines Updates aus älteren Versionen (Selbst-Austausch) entfernen
pub fn cleanup() {
    if let Ok(p) = std::env::current_exe() {
        let _ = std::fs::remove_file(p.with_extension("old.exe"));
        let _ = std::fs::remove_file(p.with_extension("new.exe"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(is_newer("v2.1.0", "2.0.0"));
        assert!(is_newer("v2.10.0", "2.9.9"));
        assert!(!is_newer("v2.0.0", "2.0.0"));
        assert!(!is_newer("v1.9.0", "2.0.0"));
        assert!(is_newer("3", "2.9"));
        assert!(!is_newer("", "2.0.0"));
    }
}
