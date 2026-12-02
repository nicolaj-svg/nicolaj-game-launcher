//! Auto-Update über GitHub-Releases: neueste Version prüfen, exe herunterladen,
//! laufende exe umbenennen (geht unter Windows), neue an ihre Stelle legen, neu starten.

use std::path::PathBuf;
use std::time::Duration;

/// Repo mit den Releases. Muss öffentlich sein (oder ein öffentliches Release-Repo).
pub const REPO: &str = "nicolaj-svg/nicolaj-game-launcher";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub url: String,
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
    let asset = j
        .get("assets")
        .and_then(|a| a.as_array())
        .and_then(|a| a.iter().find(|x| x.get("name").and_then(|n| n.as_str()).is_some_and(|n| n.to_lowercase().ends_with(".exe"))))
        .and_then(|x| x.get("browser_download_url"))
        .and_then(|u| u.as_str());
    match asset {
        Some(u) => Check::Available(Release {
            version: tag.trim_start_matches('v').to_string(),
            url: u.to_string(),
            notes: j.get("body").and_then(|v| v.as_str()).unwrap_or("").to_string(),
        }),
        None => Check::Failed("Release ohne exe".into()),
    }
}

fn old_path() -> Option<PathBuf> {
    std::env::current_exe().ok().map(|p| p.with_extension("old.exe"))
}

/// Reste eines früheren Updates entfernen
pub fn cleanup() {
    if let Some(p) = old_path() {
        let _ = std::fs::remove_file(p);
    }
}

/// Lädt die neue Version, tauscht die exe aus und startet neu. Kehrt nur bei Fehlern zurück.
pub fn install(r: &Release) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let bytes = agent()
        .get(&r.url)
        .call()
        .map_err(|e| format!("Download fehlgeschlagen: {e}"))?
        .body_mut()
        .with_config()
        .limit(200 * 1024 * 1024)
        .read_to_vec()
        .map_err(|e| e.to_string())?;
    if bytes.len() < 1024 * 1024 || &bytes[..2] != b"MZ" {
        return Err("Download ist keine gültige exe".into());
    }
    let new = exe.with_extension("new.exe");
    std::fs::write(&new, &bytes).map_err(|e| e.to_string())?;
    let old = old_path().ok_or("Pfad unbekannt")?;
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&exe, &old).map_err(|e| format!("Umbenennen fehlgeschlagen: {e}"))?;
    if let Err(e) = std::fs::rename(&new, &exe) {
        let _ = std::fs::rename(&old, &exe);
        return Err(format!("Austausch fehlgeschlagen: {e}"));
    }
    std::process::Command::new(&exe).spawn().map_err(|e| e.to_string())?;
    std::process::exit(0);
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
