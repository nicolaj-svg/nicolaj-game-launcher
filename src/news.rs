//! Neuigkeiten und Patchnotes über die öffentliche Steam-News-Schnittstelle (ohne API-Key).

use std::collections::HashMap;
use std::sync::mpsc;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct Item {
    pub title: String,
    pub url: String,
    pub date: i64,
    pub feed: String,
}

pub enum St {
    Loading,
    Ready(Vec<Item>),
}

pub struct News {
    map: HashMap<String, St>,
    tx: mpsc::Sender<(String, Vec<Item>)>,
    rx: mpsc::Receiver<(String, Vec<Item>)>,
}

pub fn parse(text: &str) -> Vec<Item> {
    let Ok(j) = serde_json::from_str::<serde_json::Value>(text) else { return vec![] };
    let items = j.pointer("/appnews/newsitems").and_then(|v| v.as_array()).cloned().unwrap_or_default();
    items
        .iter()
        .filter_map(|it| {
            let s = |k: &str| it.get(k).and_then(|v| v.as_str()).unwrap_or("").trim().to_string();
            let title = s("title");
            let url = s("url");
            if title.is_empty() || url.is_empty() {
                return None;
            }
            Some(Item { title, url, date: it.get("date").and_then(|v| v.as_i64()).unwrap_or(0), feed: s("feedlabel") })
        })
        .take(3)
        .collect()
}

impl News {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { map: HashMap::new(), tx, rx }
    }

    pub fn pump(&mut self) {
        while let Ok((id, items)) = self.rx.try_recv() {
            self.map.insert(id, St::Ready(items));
        }
    }

    /// News einer Steam-App; lädt beim ersten Aufruf im Hintergrund
    pub fn get(&mut self, app: &str, ctx: &eframe::egui::Context) -> Option<&[Item]> {
        if !self.map.contains_key(app) && std::env::var("NICOLAJ_DEMO").is_ok() {
            let demo = r#"{"appnews":{"newsitems":[{"title":"Release Notes for 12/1/2026","url":"https://example.com/1","feedlabel":"Community Announcements","date":1764590000},{"title":"Neue Operation startet heute – alle Infos zum Battle Pass","url":"https://example.com/2","feedlabel":"PC Games","date":1764400000},{"title":"Patch 1.4: Matchmaking-Verbesserungen","url":"https://example.com/3","feedlabel":"Steam","date":1764100000}]}}"#;
            self.map.insert(app.to_string(), St::Ready(parse(demo)));
        }
        if !self.map.contains_key(app) {
            self.map.insert(app.to_string(), St::Loading);
            let (tx, id, ctx) = (self.tx.clone(), app.to_string(), ctx.clone());
            std::thread::spawn(move || {
                let url = format!("https://api.steampowered.com/ISteamNews/GetNewsForApp/v2/?appid={id}&count=6&maxlength=1&format=json");
                let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).build().into();
                let items = agent.get(&url).call().ok().and_then(|mut r| r.body_mut().read_to_string().ok()).map(|t| parse(&t)).unwrap_or_default();
                let _ = tx.send((id, items));
                ctx.request_repaint();
            });
        }
        match self.map.get(app) {
            Some(St::Ready(v)) if !v.is_empty() => Some(v),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_steam_news() {
        let t = r#"{"appnews":{"appid":730,"newsitems":[{"gid":"1","title":"Counter-Strike 2 Update","url":"https://steamstore-a.akamaihd.net/news/externalpost/steam_community_announcements/1","feedlabel":"Community Announcements","date":1764600000},{"title":"","url":"x"},{"title":"Zweites","url":"https://x.y/2","date":1764500000,"feedlabel":"PC Gamer"}]}}"#;
        let v = super::parse(t);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].title, "Counter-Strike 2 Update");
        assert_eq!(v[1].feed, "PC Gamer");
    }
}
