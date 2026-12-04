//! Tray-Icon (mit „Zuletzt gespielt“ zum Direktstart), globaler Hotkey Strg+Alt+G
//! und Autostart mit Windows.

#[cfg_attr(not(windows), allow(dead_code))]
pub enum Msg {
    Show,
    Quit,
    Play(String),
}

#[cfg(windows)]
mod imp {
    use super::Msg;
    use eframe::egui::Context;
    use global_hotkey::hotkey::{Code, HotKey, Modifiers};
    use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
    use std::sync::{Arc, mpsc};
    use tray_icon::menu::{Menu, MenuEvent, MenuEventHandler, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

    pub struct Tray {
        icon: TrayIcon,
        _hotkey: Option<GlobalHotKeyManager>,
        pub rx: mpsc::Receiver<Msg>,
    }

    fn menu(recent: &[(String, String)]) -> Menu {
        let m = Menu::new();
        let _ = m.append(&MenuItem::with_id("show", "Launcher öffnen", true, None));
        if !recent.is_empty() {
            let _ = m.append(&PredefinedMenuItem::separator());
            for (id, name) in recent.iter().take(5) {
                let _ = m.append(&MenuItem::with_id(format!("play:{id}"), format!("▶  {name}"), true, None));
            }
        }
        let _ = m.append(&PredefinedMenuItem::separator());
        let _ = m.append(&MenuItem::with_id("quit", "Beenden", true, None));
        m
    }

    pub fn create(ctx: &Context, recent: &[(String, String)]) -> Option<Tray> {
        let (tx, rx) = mpsc::channel();
        let img =
            image::load_from_memory(include_bytes!("../assets/icon.png")).ok()?.resize(32, 32, image::imageops::FilterType::Triangle).to_rgba8();
        let (w, h) = img.dimensions();
        let ic = Icon::from_rgba(img.into_raw(), w, h).ok()?;
        let icon = TrayIconBuilder::new()
            .with_icon(ic)
            .with_tooltip("Allet wat man brocht")
            .with_menu(Box::new(menu(recent)))
            .with_menu_on_left_click(false)
            .build()
            .ok()?;

        let (t1, c1) = (tx.clone(), ctx.clone());
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                let _ = t1.send(Msg::Show);
                c1.request_repaint();
            }
        }));
        let (t2, c2) = (tx.clone(), ctx.clone());
        let handler: MenuEventHandler = Arc::new(move |e: MenuEvent| {
            let id = e.id.0.clone();
            let m = if id == "show" {
                Msg::Show
            } else if id == "quit" {
                Msg::Quit
            } else if let Some(g) = id.strip_prefix("play:") {
                Msg::Play(g.to_string())
            } else {
                return;
            };
            let _ = t2.send(m);
            c2.request_repaint();
        });
        MenuEvent::set_event_handler(Some(handler));

        let hotkey = GlobalHotKeyManager::new().ok();
        if let Some(m) = &hotkey {
            let _ = m.register(HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyG));
            let (t3, c3) = (tx, ctx.clone());
            GlobalHotKeyEvent::set_event_handler(Some(move |e: GlobalHotKeyEvent| {
                if e.state == HotKeyState::Pressed {
                    let _ = t3.send(Msg::Show);
                    c3.request_repaint();
                }
            }));
        }
        Some(Tray { icon, _hotkey: hotkey, rx })
    }

    impl Tray {
        pub fn set_recent(&self, recent: &[(String, String)]) {
            self.icon.set_menu(Some(Box::new(menu(recent))));
        }
    }

    const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";

    pub fn set_autostart(on: bool) -> Result<(), String> {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        let (k, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN).map_err(|e| e.to_string())?;
        if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            k.set_value("NicolajLauncher", &format!("\"{}\" --tray", exe.display())).map_err(|e| e.to_string())
        } else {
            let _ = k.delete_value("NicolajLauncher");
            Ok(())
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Msg;
    use eframe::egui::Context;
    use std::sync::mpsc;

    pub struct Tray {
        pub rx: mpsc::Receiver<Msg>,
    }

    pub fn create(_: &Context, _: &[(String, String)]) -> Option<Tray> {
        None
    }

    impl Tray {
        pub fn set_recent(&self, _: &[(String, String)]) {}
    }

    pub fn set_autostart(_: bool) -> Result<(), String> {
        Err("nur unter Windows".into())
    }
}

pub use imp::*;
