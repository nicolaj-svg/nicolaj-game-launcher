//! Spielzeit messen: Alle paar Sekunden wird geschaut, welche Spiele laufen
//! (Prozess liegt im Installationsordner oder hat einen bekannten Namen).
//! Funktioniert auch, wenn das Spiel nicht über den Launcher gestartet wurde.

use eframe::egui::Context;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Clone, Debug)]
pub struct Target {
    pub id: String,
    /// Installationsordner, klein geschrieben, mit abschließendem Trenner
    pub dir: Option<String>,
    /// Prozessnamen (klein), z. B. "valorant-win64-shipping.exe"
    pub names: Vec<String>,
}

pub struct Tick {
    pub running: Vec<String>,
    pub secs: u64,
}

pub struct Tracker {
    targets: Arc<Mutex<Vec<Target>>>,
    pub rx: mpsc::Receiver<Tick>,
}

const INTERVAL: Duration = Duration::from_secs(5);

/// Ordner normalisieren: "C:/Games/X" → "c:\games\x\"
pub fn norm_dir(d: &str) -> Option<String> {
    let mut s = d.trim().replace('/', "\\").to_lowercase();
    // zu allgemeine Ordner nie überwachen
    if s.len() < 6 {
        return None;
    }
    if !s.ends_with('\\') {
        s.push('\\');
    }
    for bad in ["\\desktop\\", "\\downloads\\", "\\program files\\", "\\program files (x86)\\", "\\windows\\"] {
        if s.ends_with(bad) {
            return None;
        }
    }
    Some(s)
}

pub fn matches(t: &Target, exe_lower: &str, name_lower: &str) -> bool {
    if let Some(d) = &t.dir {
        if exe_lower.starts_with(d.as_str()) {
            return true;
        }
    }
    t.names.iter().any(|n| n == name_lower)
}

impl Tracker {
    pub fn start(ctx: &Context) -> Self {
        let targets: Arc<Mutex<Vec<Target>>> = Arc::new(Mutex::new(vec![]));
        let (tx, rx) = mpsc::channel();
        let (t2, ctx) = (targets.clone(), ctx.clone());
        std::thread::spawn(move || {
            let Ok(mut sys) = System::new() else { return };
            let mut last = Instant::now();
            loop {
                std::thread::sleep(INTERVAL);
                sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_exe(UpdateKind::OnlyIfNotSet));
                let targets = t2.lock().unwrap().clone();
                let mut running: Vec<String> = Vec::new();
                for p in sys.processes().values() {
                    let exe = p.exe().map(|e| e.to_string_lossy().replace('/', "\\").to_lowercase()).unwrap_or_default();
                    let name = p.name().to_string_lossy().to_lowercase();
                    for t in &targets {
                        if !running.contains(&t.id) && matches(t, &exe, &name) {
                            running.push(t.id.clone());
                        }
                    }
                }
                // Lücken (Standby) nicht als Spielzeit zählen
                let secs = last.elapsed().as_secs().min(20);
                last = Instant::now();
                if tx.send(Tick { running, secs }).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self { targets, rx }
    }

    pub fn set_targets(&self, t: Vec<Target>) {
        *self.targets.lock().unwrap() = t;
    }
}

/// Spielzeit hübsch: "35 Min.", "4,5 Std.", "128 Std."
pub fn fmt_dur(secs: u64) -> String {
    let m = secs / 60;
    if m < 60 {
        format!("{m} Min.")
    } else if m < 600 {
        let tenths = (secs as f64 / 360.0).round() as u64;
        if tenths % 10 == 0 { format!("{} Std.", tenths / 10) } else { format!("{},{} Std.", tenths / 10, tenths % 10) }
    } else {
        let h = m / 60;
        if h >= 1000 { format!("{}.{:03} Std.", h / 1000, h % 1000) } else { format!("{h} Std.") }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirs_and_matching() {
        assert_eq!(norm_dir("C:/Games/Tarkov").as_deref(), Some("c:\\games\\tarkov\\"));
        assert_eq!(norm_dir("C:\\Users\\x\\Desktop"), None);
        let t = Target {
            id: "a".into(),
            dir: norm_dir("D:\\SteamLibrary\\steamapps\\common\\Counter-Strike Global Offensive"),
            names: vec!["lor.exe".into()],
        };
        assert!(matches(&t, "d:\\steamlibrary\\steamapps\\common\\counter-strike global offensive\\game\\bin\\win64\\cs2.exe", "cs2.exe"));
        assert!(!matches(&t, "d:\\steamlibrary\\steamapps\\common\\counter-strike 2x\\a.exe", "a.exe"));
        assert!(matches(&t, "", "lor.exe"));
    }

    #[test]
    fn durations() {
        assert_eq!(fmt_dur(35 * 60), "35 Min.");
        assert_eq!(fmt_dur(4 * 3600 + 1800), "4,5 Std.");
        assert_eq!(fmt_dur(3 * 3600), "3 Std.");
        assert_eq!(fmt_dur(128 * 3600 + 100), "128 Std.");
        assert_eq!(fmt_dur(1234 * 3600), "1.234 Std.");
    }
}
