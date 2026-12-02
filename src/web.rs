//! Backup-Bilder aus dem Netz: Google Bilder (Bing als Ersatz, falls Google blockt)
//! und die Steam-Store-API für Spiele, die nicht über Steam installiert sind.

use regex::Regex;
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Hash, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Hochkant-Cover (Karte in der Bibliothek)
    Tile,
    /// Breites Hintergrundbild (Hero)
    Hero,
}

#[derive(Clone, Copy, Hash, PartialEq, Eq, Debug)]
pub enum Engine {
    Google,
    Bing,
}

pub const UA: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
/// Google liefert textbasierten Browsern noch HTML ohne JavaScript-Pflicht.
const UA_BASIC: &str = "Lynx/2.9.2 libwww-FM/2.14 SSL-MM/1.4.1 OpenSSL/3.0.13";
/// Überspringt die EU-Cookie-Abfrage (consent.google.com).
const GOOGLE_COOKIE: &str = "CONSENT=YES+cb.20240101-00-p0.de+FX+111; SOCS=CAESHAgBEhJnd3NfMjAyNDAxMDEtMF9SQzIaAmRlIAEaBgiAo_CmBg";

#[derive(Debug)]
pub enum Fail {
    /// Netzwerkproblem – später erneut versuchen, nicht als „fehlt“ merken
    Net,
    /// Gibt es wirklich nicht (404, keine Treffer)
    Missing,
}

pub type Res<T> = Result<T, Fail>;

fn map_err(e: ureq::Error) -> Fail {
    match e {
        ureq::Error::StatusCode(404 | 410 | 403 | 400) => Fail::Missing,
        _ => Fail::Net,
    }
}

pub fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(15)))
        .user_agent(UA)
        .build()
        .into()
}

pub fn get_bytes(agent: &ureq::Agent, url: &str) -> Res<Vec<u8>> {
    agent
        .get(url)
        .header(
            "Accept",
            "image/avif,image/webp,image/png,image/jpeg,*/*;q=0.8",
        )
        .call()
        .map_err(map_err)?
        .body_mut()
        .with_config()
        .limit(25 * 1024 * 1024)
        .read_to_vec()
        .map_err(|_| Fail::Net)
}

fn get_text(agent: &ureq::Agent, url: &str, ua: &str, cookie: Option<&str>) -> Res<String> {
    let mut req = agent
        .get(url)
        .header("User-Agent", ua)
        .header("Accept-Language", "de-DE,de;q=0.9,en;q=0.8");
    if let Some(c) = cookie {
        req = req.header("Cookie", c);
    }
    req.call()
        .map_err(|e| match e {
            ureq::Error::StatusCode(429 | 503) => Fail::Net,
            e => map_err(e),
        })?
        .body_mut()
        .with_config()
        .limit(8 * 1024 * 1024)
        .read_to_string()
        .map_err(|_| Fail::Net)
}

// ---------- Suchbegriffe ----------

/// Macht aus Spiel- oder Dateinamen einen brauchbaren Suchbegriff.
/// "FortniteClient-Win64-Shipping" → "Fortnite Client", "Rocket League®" → "Rocket League"
pub fn clean_name(name: &str) -> String {
    static JUNK: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?i)(\.exe$|[-_ ]?win(32|64)|[-_ ]?shipping|[-_ ]x(64|86)\b|[-_ ]launcher$)")
            .unwrap()
    });
    let s: String = name
        .chars()
        .filter(|c| !matches!(c, '™' | '®' | '©'))
        .collect();
    let s = JUNK.replace_all(&s, " ").to_string();
    // CamelCase trennen: "FortniteClient" → "Fortnite Client"
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == '_' || c == '-' {
            out.push(' ');
            continue;
        }
        if i > 0 && c.is_uppercase() && chars[i - 1].is_lowercase() {
            out.push(' ');
        }
        out.push(c);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn query_for(name: &str, kind: Kind) -> String {
    let n = clean_name(name);
    match kind {
        Kind::Tile => format!("{n} game cover art"),
        Kind::Hero => format!("{n} game wallpaper"),
    }
}

pub fn urlencode(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                o.push(b as char)
            }
            b' ' => o.push('+'),
            _ => o.push_str(&format!("%{b:02X}")),
        }
    }
    o
}

fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into()
}

fn unescape(s: &str) -> String {
    s.replace("\\u003d", "=")
        .replace("\\u0026", "&")
        .replace("\\u003D", "=")
        .replace("\\u002F", "/")
        .replace("\\/", "/")
        .replace("&amp;", "&")
}

pub fn search_url(engine: Engine, query: &str, kind: Kind, basic: bool) -> String {
    let q = urlencode(query);
    match engine {
        Engine::Google => {
            let ar = if kind == Kind::Tile { "t" } else { "w" };
            let mut u = format!(
                "https://www.google.com/search?q={q}&tbm=isch&tbs=isz:l,iar:{ar}&hl=de&safe=active"
            );
            if basic {
                u.push_str("&gbv=1");
            }
            u
        }
        Engine::Bing => {
            let ar = if kind == Kind::Tile { "tall" } else { "wide" };
            format!(
                "https://www.bing.com/images/search?q={q}&qft=+filterui:imagesize-large+filterui:aspect-{ar}&form=IRFLTR&first=1&adlt=strict"
            )
        }
    }
}

// ---------- Parser ----------

fn is_engine_host(url: &str) -> bool {
    let host = url.split('/').nth(2).unwrap_or("").to_lowercase();
    host.ends_with("gstatic.com")
        || host.contains("google.")
        || host.ends_with("bing.com")
        || host.ends_with("bing.net")
        || host.ends_with("mm.bing.net")
        || host.ends_with("youtube.com")
        || host.ends_with("ytimg.com")
}

/// Bild-URLs aus einer Google-Bildersuche. Reihenfolge = Google-Ranking.
/// 1. Originalbilder aus den eingebetteten Daten `["https://…",höhe,breite]`
/// 2. `imgurl=`-Links (Basis-HTML)
/// 3. Notlösung: Google-Vorschaubilder (klein, aber besser als nichts)
pub fn parse_google(html: &str) -> Vec<String> {
    static ARR: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"\["(https?://[^"\s]+?)",(\d{2,5}),(\d{2,5})\]"#).unwrap());
    static IMGURL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"imgurl=(https?(?:%3A|:)[^&"'\s]+)"#).unwrap());
    static TBN: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"https://encrypted-tbn\d\.gstatic\.com/images\?q=tbn:[A-Za-z0-9_\-]+(?:&amp;s|&s)?"#,
        )
        .unwrap()
    });
    let text = unescape(html);
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    let mut push = |u: String, out: &mut Vec<String>| {
        if seen.insert(u.clone()) {
            out.push(u);
        }
    };
    for c in ARR.captures_iter(&text) {
        let (u, h, w) = (
            &c[1],
            c[2].parse::<u32>().unwrap_or(0),
            c[3].parse::<u32>().unwrap_or(0),
        );
        if is_engine_host(u) || h.min(w) < 150 {
            continue;
        }
        push(u.to_string(), &mut out);
    }
    for c in IMGURL.captures_iter(&text) {
        let u = percent_decode(&c[1]);
        if !is_engine_host(&u) {
            push(u, &mut out);
        }
    }
    if out.is_empty() {
        for m in TBN.find_iter(&text) {
            push(m.as_str().replace("&amp;", "&"), &mut out);
        }
    }
    out
}

/// Bild-URLs aus einer Bing-Bildersuche (`m="{…murl…}"`-Attribute).
pub fn parse_bing(html: &str) -> Vec<String> {
    static MURL: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"murl(?:&quot;|"):(?:&quot;|")(.*?)(?:&quot;|")"#).unwrap());
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for c in MURL.captures_iter(html) {
        let u = unescape(&c[1]);
        if u.starts_with("http") && !is_engine_host(&u) && seen.insert(u.clone()) {
            out.push(u);
        }
    }
    out
}

fn looks_blocked(html: &str) -> bool {
    html.contains("/sorry/index")
        || html.contains("unusual traffic")
        || html.contains("ungewöhnlichen Datenverkehr")
}

// ---------- Drosselung: Google nicht mit Anfragen fluten ----------

struct Gate {
    last: Option<Instant>,
    blocked_until: Option<Instant>,
}
static GOOGLE: LazyLock<Mutex<Gate>> = LazyLock::new(|| {
    Mutex::new(Gate {
        last: None,
        blocked_until: None,
    })
});
static BING: LazyLock<Mutex<Gate>> = LazyLock::new(|| {
    Mutex::new(Gate {
        last: None,
        blocked_until: None,
    })
});

fn gate(engine: Engine) -> &'static Mutex<Gate> {
    match engine {
        Engine::Google => &GOOGLE,
        Engine::Bing => &BING,
    }
}

/// Führt eine Suche aus; höchstens eine Anfrage pro Sekunde und Suchmaschine.
/// Nach einer Sperre (Captcha/429) wird die Suchmaschine 15 Minuten ausgelassen.
pub fn search(agent: &ureq::Agent, engine: Engine, query: &str, kind: Kind) -> Res<Vec<String>> {
    let mut g = gate(engine).lock().unwrap();
    if g.blocked_until.is_some_and(|t| Instant::now() < t) {
        return Err(Fail::Net);
    }
    if let Some(last) = g.last {
        let wait = Duration::from_millis(1100).saturating_sub(last.elapsed());
        std::thread::sleep(wait);
    }
    let attempts: &[(bool, &str)] = match engine {
        Engine::Google => &[(false, UA), (true, UA_BASIC)],
        Engine::Bing => &[(false, UA)],
    };
    let cookie = (engine == Engine::Google).then_some(GOOGLE_COOKIE);
    let mut net_err = false;
    for &(basic, ua) in attempts {
        let url = search_url(engine, query, kind, basic);
        let r = get_text(agent, &url, ua, cookie);
        g.last = Some(Instant::now());
        match r {
            Ok(html) => {
                if looks_blocked(&html) {
                    g.blocked_until = Some(Instant::now() + Duration::from_secs(15 * 60));
                    return Err(Fail::Net);
                }
                let v = match engine {
                    Engine::Google => parse_google(&html),
                    Engine::Bing => parse_bing(&html),
                };
                if !v.is_empty() {
                    return Ok(v);
                }
            }
            Err(Fail::Net) => net_err = true,
            Err(Fail::Missing) => {}
        }
    }
    if net_err {
        Err(Fail::Net)
    } else {
        Err(Fail::Missing)
    }
}

// ---------- Steam-Store ----------

pub fn norm(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

/// Sucht ein Spiel per Name im Steam-Store und liefert die App-ID, wenn der Name passt.
pub fn steam_search(agent: &ureq::Agent, name: &str) -> Res<String> {
    let url = format!(
        "https://store.steampowered.com/api/storesearch/?term={}&l=german&cc=DE",
        urlencode(&clean_name(name))
    );
    let t = get_text(agent, &url, UA, None)?;
    let j: serde_json::Value = serde_json::from_str(&t).map_err(|_| Fail::Net)?;
    let want = norm(&clean_name(name));
    if want.len() < 2 {
        return Err(Fail::Missing);
    }
    let items = j
        .get("items")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    for it in items.iter().take(5) {
        let n = norm(it.get("name").and_then(|v| v.as_str()).unwrap_or(""));
        let close = n == want
            || ((n.starts_with(&want) || want.starts_with(&n))
                && n.len().min(want.len()) * 10 >= n.len().max(want.len()) * 7);
        if close {
            if let Some(id) = it.get("id").and_then(|v| v.as_u64()) {
                return Ok(id.to_string());
            }
        }
    }
    Err(Fail::Missing)
}

/// Kandidaten über die Steam-App-Details (neue Spiele liegen in gehashten Ordnern).
pub fn steam_app_cands(agent: &ureq::Agent, id: &str, kind: Kind) -> Res<Vec<String>> {
    let url = format!("https://store.steampowered.com/api/appdetails?appids={id}&l=german");
    let t = get_text(agent, &url, UA, None)?;
    let j: serde_json::Value = serde_json::from_str(&t).map_err(|_| Fail::Net)?;
    let d = j.get(id).and_then(|v| v.get("data")).ok_or(Fail::Missing)?;
    let s = |k: &str| d.get(k).and_then(|v| v.as_str()).map(|x| x.to_string());
    let mut v = Vec::new();
    if let Some(h) = s("header_image") {
        let base = h.split('?').next().unwrap_or(&h);
        let dir = &base[..base.rfind('/').map(|i| i + 1).unwrap_or(0)];
        match kind {
            Kind::Tile => {
                v.push(format!("{dir}library_600x900_2x.jpg"));
                v.push(format!("{dir}library_600x900.jpg"));
            }
            Kind::Hero => {
                v.push(format!("{dir}library_hero.jpg"));
                v.extend(s("background_raw"));
            }
        }
    }
    if v.is_empty() {
        Err(Fail::Missing)
    } else {
        Ok(v)
    }
}

pub fn steam_cdn(id: &str, kind: Kind) -> Vec<String> {
    let cdn = format!("https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/");
    match kind {
        Kind::Tile => vec![
            format!("{cdn}library_600x900_2x.jpg"),
            format!("{cdn}library_600x900.jpg"),
        ],
        Kind::Hero => vec![format!("{cdn}library_hero.jpg")],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn google_embedded_arrays() {
        let html = r#"AF_initDataCallback({key: 'ds:1', data:[null,[["https://encrypted-tbn0.gstatic.com/images?q=tbn:ANd9GcQ",194,259],["https://cdn.example.com/art/valorant-key-art.jpg?w=1920&h=1080",1080,1920],["https://img.example.org/x.png",1440,2560],["https://tiny.example.org/icon.png",64,64]]]});"#;
        let v = parse_google(html);
        assert_eq!(
            v,
            vec![
                "https://cdn.example.com/art/valorant-key-art.jpg?w=1920&h=1080",
                "https://img.example.org/x.png"
            ]
        );
    }

    #[test]
    fn google_basic_html_imgurl_and_thumbs() {
        let html = r#"<a href="/imgres?imgurl=https%3A%2F%2Fwww.example.com%2Fcover.jpg&amp;imgrefurl=https%3A%2F%2Fexample.com"><img src="https://encrypted-tbn0.gstatic.com/images?q=tbn:abc123&amp;s"></a>"#;
        assert_eq!(
            parse_google(html),
            vec!["https://www.example.com/cover.jpg"]
        );
        let only_thumbs = r#"<img class="DS1iW" src="https://encrypted-tbn0.gstatic.com/images?q=tbn:ANd9GcR_x-Y&amp;s">"#;
        assert_eq!(
            parse_google(only_thumbs),
            vec!["https://encrypted-tbn0.gstatic.com/images?q=tbn:ANd9GcR_x-Y&s"]
        );
    }

    #[test]
    fn bing_murl() {
        let html = r#"<a class="iusc" m="{&quot;cid&quot;:&quot;x&quot;,&quot;purl&quot;:&quot;https://site.com/&quot;,&quot;murl&quot;:&quot;https://images.site.com/lol-wallpaper.jpg&quot;,&quot;turl&quot;:&quot;https://tse1.mm.bing.net/th?id=1&quot;}">"#;
        assert_eq!(
            parse_bing(html),
            vec!["https://images.site.com/lol-wallpaper.jpg"]
        );
    }

    #[test]
    fn names() {
        assert_eq!(
            clean_name("FortniteClient-Win64-Shipping"),
            "Fortnite Client"
        );
        assert_eq!(clean_name("Rocket League®"), "Rocket League");
        assert_eq!(clean_name("VALORANT"), "VALORANT");
        assert_eq!(clean_name("my_cool_game"), "my cool game");
        assert_eq!(
            query_for("Legends of Runeterra", Kind::Hero),
            "Legends of Runeterra game wallpaper"
        );
    }

    #[test]
    fn urls() {
        assert!(
            search_url(Engine::Google, "a b&c", Kind::Tile, false)
                .contains("q=a+b%26c&tbm=isch&tbs=isz:l,iar:t")
        );
        assert!(search_url(Engine::Bing, "x", Kind::Hero, false).contains("aspect-wide"));
    }
}
