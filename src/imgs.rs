use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

enum St {
    Loading,
    Ready(TextureHandle),
    Failed,
}

struct Job {
    key: String,
    max_w: u32,
}

/// Lädt Bilder (URL oder lokale Datei) im Hintergrund und cached sie als Texturen.
pub struct Imgs {
    map: HashMap<String, St>,
    jobs: mpsc::Sender<Job>,
    done: mpsc::Receiver<(String, Option<ColorImage>)>,
}

fn fetch(agent: &ureq::Agent, key: &str) -> Option<Vec<u8>> {
    if key.starts_with("http") {
        agent.get(key).call().ok()?.body_mut().read_to_vec().ok()
    } else {
        std::fs::read(key).ok()
    }
}

impl Imgs {
    pub fn new(ctx: &Context) -> Self {
        let (jtx, jrx) = mpsc::channel::<Job>();
        let (dtx, drx) = mpsc::channel();
        let jrx = Arc::new(Mutex::new(jrx));
        for _ in 0..4 {
            let (jrx, dtx, ctx) = (jrx.clone(), dtx.clone(), ctx.clone());
            std::thread::spawn(move || {
                let agent: ureq::Agent = ureq::Agent::config_builder()
                    .timeout_global(Some(Duration::from_secs(12)))
                    .build()
                    .into();
                loop {
                    let job = match jrx.lock().unwrap().recv() {
                        Ok(j) => j,
                        Err(_) => break,
                    };
                    let img = fetch(&agent, &job.key).and_then(|b| image::load_from_memory(&b).ok()).map(|mut im| {
                        if im.width() > job.max_w {
                            im = im.resize(job.max_w, job.max_w * 4, image::imageops::FilterType::Triangle);
                        }
                        let rgba = im.to_rgba8();
                        ColorImage::from_rgba_unmultiplied([rgba.width() as usize, rgba.height() as usize], rgba.as_raw())
                    });
                    let _ = dtx.send((job.key, img));
                    ctx.request_repaint();
                }
            });
        }
        Self { map: HashMap::new(), jobs: jtx, done: drx }
    }

    pub fn pump(&mut self, ctx: &Context) {
        while let Ok((k, img)) = self.done.try_recv() {
            let st = match img {
                Some(ci) => St::Ready(ctx.load_texture(&k, ci, TextureOptions::LINEAR)),
                None => St::Failed,
            };
            self.map.insert(k, st);
        }
    }

    /// Erste verfügbare Quelle der Fallback-Kette; None solange noch geladen wird oder alles fehlschlug.
    pub fn get(&mut self, urls: &[String], max_w: u32) -> Option<TextureHandle> {
        for u in urls {
            match self.map.get(u) {
                Some(St::Ready(t)) => return Some(t.clone()),
                Some(St::Loading) => return None,
                Some(St::Failed) => continue,
                None => {
                    self.map.insert(u.clone(), St::Loading);
                    let _ = self.jobs.send(Job { key: u.clone(), max_w });
                    return None;
                }
            }
        }
        None
    }
}
