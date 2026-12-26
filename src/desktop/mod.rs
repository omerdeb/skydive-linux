mod clipboard;
mod hand;
mod keymap;
pub mod keys;
pub mod kwin;
pub mod shortcuts;
pub mod wayland;
pub mod x11;

use crate::{access, commands::norm};
use gio::prelude::*;
use kwin::Kwin;
use std::{
    process::Command,
    sync::{Arc, RwLock},
};
use wayland::{CapturedFrame, TokenCallback, WaylandPortal};

/// How the desktop is reached: KWin itself on Plasma, the portal on other Wayland desktops, X11 elsewhere.
#[derive(Clone)]
enum Way {
    Kwin(Kwin),
    Portal(WaylandPortal),
    X11,
}

#[derive(Clone)]
pub struct DesktopController {
    way: Way,
    /// The screen the model saw last: left, top, width and height.
    screen: Arc<RwLock<Option<(i32, i32, u32, u32)>>>,
}

/// By the name of its desktop file.
pub fn launch(id: &str) -> Result<(), String> {
    let app = gio::DesktopAppInfo::new(id).ok_or_else(|| format!("Uygulama bulunamadı: {id}"))?;
    app.launch(&[], gio::AppLaunchContext::NONE).map_err(|e| format!("Uygulama başlatılamadı: {e}"))
}

/// Runs what X11 does, which waits, out of the threads that must not.
async fn on_x11<T: Send + 'static>(work: impl FnOnce(x11::X11Driver) -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(move || work(x11::X11Driver::connect()?)).await.map_err(|e| e.to_string())?
}

impl DesktopController {
    pub fn new(restore_token: Option<String>, on_token: TokenCallback) -> Self {
        let is_wayland = std::env::var("XDG_SESSION_TYPE").unwrap_or_default().eq_ignore_ascii_case("wayland")
            || std::env::var_os("WAYLAND_DISPLAY").is_some();
        let way = match Kwin::new() {
            Some(kwin) => Way::Kwin(kwin),
            None if is_wayland => Way::Portal(WaylandPortal::new(restore_token, on_token)),
            None => Way::X11,
        };
        Self { way, screen: Arc::default() }
    }

    #[cfg(test)]
    pub fn none() -> Self {
        Self { way: Way::X11, screen: Arc::default() }
    }

    /// From the 0..1000 of the model to the desktop.
    pub fn place(&self, nx: f64, ny: f64) -> Option<(f64, f64)> {
        let (left, top, w, h) = (*self.screen.read().ok()?)?;
        let (x, y) = keys::denormalize(nx, ny, w, h);
        Some((left as f64 + x, top as f64 + y))
    }

    pub fn name(&self) -> &'static str {
        match self.way {
            Way::Kwin(_) => "kwin",
            Way::Portal(_) => "portal",
            Way::X11 => "x11",
        }
    }

    pub fn kwin(&self) -> Option<&Kwin> {
        if let Way::Kwin(kwin) = &self.way { Some(kwin) } else { None }
    }

    pub fn is_wayland(&self) -> bool {
        !matches!(self.way, Way::X11)
    }

    /// Whether it can act without asking the person first.
    pub fn is_connected(&self) -> bool {
        match &self.way {
            Way::Kwin(_) => true,
            Way::Portal(portal) => portal.is_connected(),
            Way::X11 => x11::X11Driver::connect().is_ok(),
        }
    }

    pub async fn connect_portal(&self) -> Result<(), String> {
        match &self.way {
            Way::Kwin(kwin) => kwin.desktop().await.map(|_| ()),
            Way::Portal(portal) => portal.connect().await,
            Way::X11 => on_x11(|_| Ok(())).await,
        }
    }

    pub async fn reset_portal(&self) -> Result<(), String> {
        match &self.way {
            Way::Portal(portal) => portal.reset().await,
            _ => Ok(()),
        }
    }

    /// The screen, and in words what is in the window in front.
    pub async fn observe(&self, may_ask: bool) -> Result<(CapturedFrame, String, String), String> {
        let (frame, tree) = match &self.way {
            Way::Kwin(kwin) => kwin.observe().await?,
            way => {
                let frame = match way {
                    Way::Portal(portal) => portal.capture_frame(may_ask).await?,
                    _ => on_x11(|x| x.capture_frame()).await?,
                };
                (frame, tokio::task::spawn_blocking(access::inspect_active_ui).await.ok().flatten())
            }
        };
        let screen = (frame.logical_x, frame.logical_y, frame.logical_w, frame.logical_h);
        if let Ok(mut seen) = self.screen.write() {
            *seen = Some(screen);
        }
        let known = matches!(self.way, Way::Kwin(_) | Way::X11).then_some(screen);
        let app = tree.as_ref().map(|t| t.app.clone()).unwrap_or_default();
        let words = tree.map(|t| t.format_compact(known)).unwrap_or_default();
        Ok((frame, words, app))
    }

    pub async fn move_mouse(&self, nx: f64, ny: f64) -> Result<(), String> {
        match &self.way {
            Way::Kwin(kwin) => kwin.move_mouse(nx, ny).await,
            Way::Portal(portal) => portal.move_mouse(nx, ny).await,
            Way::X11 => on_x11(move |x| x.move_mouse(nx, ny)).await,
        }
    }

    pub async fn click(&self, nx: f64, ny: f64, button: &str, double: bool) -> Result<(), String> {
        match &self.way {
            Way::Kwin(kwin) => kwin.click(nx, ny, button, double).await,
            Way::Portal(portal) => portal.click(nx, ny, button, double).await,
            Way::X11 => {
                let button = button.to_owned();
                on_x11(move |x| x.borrowing_mouse(|| x.click(nx, ny, &button, double))).await
            }
        }
    }

    pub async fn drag(&self, x1: f64, y1: f64, x2: f64, y2: f64) -> Result<(), String> {
        match &self.way {
            Way::Kwin(kwin) => kwin.drag((x1, y1), (x2, y2)).await,
            Way::Portal(portal) => portal.drag(x1, y1, x2, y2).await,
            Way::X11 => on_x11(move |x| x.borrowing_mouse(|| x.drag(x1, y1, x2, y2))).await,
        }
    }

    pub async fn scroll(&self, nx: f64, ny: f64, dx: i32, dy: i32) -> Result<(), String> {
        match &self.way {
            Way::Kwin(kwin) => kwin.scroll(nx, ny, dx, dy).await,
            Way::Portal(portal) => portal.scroll(nx, ny, dx, dy).await,
            Way::X11 => on_x11(move |x| x.borrowing_mouse(|| x.scroll(nx, ny, dx, dy))).await,
        }
    }

    pub async fn press_keys(&self, keys: &[String]) -> Result<(), String> {
        match &self.way {
            Way::Kwin(kwin) => kwin.press_keys(keys).await,
            Way::Portal(portal) => portal.press_keys(keys).await,
            Way::X11 => {
                let keys = keys.to_vec();
                on_x11(move |x| x.press_keys(&keys)).await
            }
        }
    }

    /// `paste`: at once, through the clipboard, which is given back. Only KWin does it.
    pub async fn type_text(&self, text: &str, active_app: &str, paste: bool) -> Result<(), String> {
        match &self.way {
            Way::Kwin(kwin) => kwin.type_text(text, paste).await,
            Way::Portal(portal) => portal.type_text(text, active_app).await,
            Way::X11 => {
                let text = text.to_owned();
                on_x11(move |x| x.type_text(&text)).await
            }
        }
    }

    /// What the program says is under a point of the model's.
    pub fn element_at(&self, nx: f64, ny: f64) -> Option<access::UiElement> {
        self.kwin()?.element_at(nx, ny)
    }

    pub fn open_app(&self, query: &str) -> Result<String, String> {
        let q = norm(query);
        if q.is_empty() {
            return Err("Uygulama adı boş.".into());
        }
        // Friendly Turkish aliases mapped to common Linux desktop IDs or names.
        let alias_candidates: &[&str] = match q.as_str() {
            "hesap makinesi" | "hesap makinesini" | "kalkulator" | "calculator" | "calc" => {
                &["org.kde.kcalc", "org.gnome.Calculator", "kcalc"]
            }
            "dosyalar" | "dosya yoneticisi" | "files" | "dolphin" => {
                &["org.kde.dolphin", "org.gnome.Nautilus", "dolphin"]
            }
            "tarayici" | "firefox" | "web" | "internet" => {
                &["firefox-esr", "firefox", "org.mozilla.firefox", "chromium", "google-chrome"]
            }
            "chrome" | "google chrome" | "chromium" => {
                &["google-chrome", "chromium", "com.google.Chrome"]
            }
            "terminal" | "konsol" | "konsole" | "ucbirim" | "uçbirim" => {
                &["org.kde.konsole", "konsole", "alacritty", "kitty", "org.gnome.Terminal"]
            }
            "ayarlar" | "sistem ayarlari" | "settings" => {
                &["systemsettings", "org.kde.systemsettings", "gnome-control-center"]
            }
            "not defteri" | "metin duzenleyici" | "editor" | "kate" | "kwrite" => {
                &["org.kde.kate", "org.kde.kwrite", "org.gnome.TextEditor"]
            }
            "ekran goruntusu" | "spectacle" | "screenshot" => {
                &["org.kde.spectacle", "gnome-screenshot"]
            }
            "kod" | "vscode" | "vs code" | "code" => &["code", "codium"],
            "discord" | "vesktop" => &["vesktop", "discord"],
            "satranc" | "satranç" | "chess" | "skydive chess" | "satranc makinesi" | "satranç makinesi" => &["skydive-chess"],
            _ => &[],
        };

        for id in alias_candidates {
            if let Some(info) = gio::DesktopAppInfo::new(&format!("{id}.desktop")) {
                info.launch(&[], gio::AppLaunchContext::NONE)
                    .map_err(|e| format!("Uygulama başlatılamadı: {e}"))?;
                return Ok(format!("{} açıldı.", info.name()));
            }
        }

        // Fuzzy search all installed desktop apps.
        let mut best: Option<(i32, gio::AppInfo)> = None;
        for app in gio::AppInfo::all() {
            if !app.should_show() {
                continue;
            }
            let name = norm(&app.name());
            let id = norm(app.id().as_deref().unwrap_or(""));
            let score = if name == q || id == format!("{q}.desktop") {
                100
            } else if name.starts_with(&q) || id.starts_with(&q) {
                80
            } else if name.contains(&q) || id.contains(&q) {
                60
            } else {
                0
            };
            if score > 0 && best.as_ref().map(|b| score > b.0).unwrap_or(true) {
                best = Some((score, app));
            }
        }

        if let Some((_, app)) = best {
            app.launch(&[], gio::AppLaunchContext::NONE)
                .map_err(|e| format!("Uygulama başlatılamadı: {e}"))?;
            return Ok(format!("{} açıldı.", app.name()));
        }

        // Direct binary fallback only if it exists on PATH and has no shell metacharacters.
        if !query.contains([' ', ';', '&', '|', '`', '$', '/']) {
            if let Some(path) = glib::find_program_in_path(query) {
                Command::new(path)
                    .spawn()
                    .map_err(|e| format!("{query} başlatılamadı: {e}"))?;
                return Ok(format!("{query} açıldı."));
            }
        }

        Err(format!("Uygulama bulunamadı: {query}"))
    }

    pub fn open_url(&self, url: &str) -> Result<String, String> {
        let trimmed = url.trim();
        if !(trimmed.starts_with("https://") || trimmed.starts_with("http://")) {
            return Err("Yalnızca http:// veya https:// bağlantıları açılabilir.".into());
        }
        browse(trimmed).map_err(|e| format!("Bağlantı açılamadı: {e}"))?;
        Ok(format!("Tarayıcıda açıldı: {trimmed}"))
    }
}

/// Opens an address in the browser of the person.
pub fn browse(url: &str) -> std::io::Result<()> {
    Command::new("xdg-open").arg(url).spawn().map(drop)
}
