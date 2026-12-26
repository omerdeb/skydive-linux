//! X11 desktop driver fallback using x11rb (RandR + XTest) and xdotool.

use crate::desktop::{keys, wayland::CapturedFrame};
use std::process::{Command, Stdio};
use x11rb::{
    connection::Connection,
    protocol::{randr, xproto::ConnectionExt as _, xtest::ConnectionExt as _},
    rust_connection::RustConnection,
};

pub struct X11Driver {
    width: u32,
    height: u32,
}

/// Waits until the server did it: what is only sent can be lost when the connection closes, and a button would stay down.
fn done(conn: &RustConnection) -> Result<(), String> {
    conn.get_input_focus().map_err(|e| e.to_string())?.reply().map(drop).map_err(|e| e.to_string())
}

impl X11Driver {
    pub fn connect() -> Result<Self, String> {
        let (conn, screen_num) =
            RustConnection::connect(None).map_err(|e| format!("X11 bağlantısı yok: {e}"))?;
        let screen = &conn.setup().roots[screen_num];
        let mut width = screen.width_in_pixels as u32;
        let mut height = screen.height_in_pixels as u32;
        if let Ok(cookie) = randr::get_monitors(&conn, screen.root, true) {
            if let Ok(reply) = cookie.reply() {
                if let Some(m) = reply
                    .monitors
                    .iter()
                    .find(|m| m.primary)
                    .or_else(|| reply.monitors.first())
                {
                    width = m.width as u32;
                    height = m.height as u32;
                }
            }
        }
        Ok(Self {
            width: width.max(1),
            height: height.max(1),
        })
    }

    pub fn geometry(&self) -> (i32, i32, u32, u32) {
        (0, 0, self.width, self.height)
    }

    pub fn capture_frame(&self) -> Result<CapturedFrame, String> {
        let path = std::env::temp_dir().join(format!("skydive_x11_{}.png", uuid::Uuid::new_v4().simple()));
        let ok = if glib::find_program_in_path("scrot").is_some() {
            Command::new("scrot")
                .arg(&path)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else if glib::find_program_in_path("import").is_some() {
            Command::new("import")
                .args(["-window", "root"])
                .arg(&path)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else if glib::find_program_in_path("spectacle").is_some() {
            Command::new("spectacle")
                .args(["-b", "-n", "-m", "-o"])
                .arg(&path)
                .status()
                .map(|s| s.success())
                .unwrap_or(false)
        } else {
            false
        };
        if !ok {
            let _ = std::fs::remove_file(&path);
            return Err("X11 ekran görüntüsü alınamadı (scrot/spectacle gerekli).".into());
        }
        let png = std::fs::read(&path).map_err(|e| e.to_string());
        let _ = std::fs::remove_file(&path);
        crate::desktop::wayland::encode_jpeg_frame(&png?, self.geometry())
    }

    /// The mouse is the person's: it goes back to where it was.
    pub fn borrowing_mouse(&self, work: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
        let (conn, screen) = RustConnection::connect(None).map_err(|e| e.to_string())?;
        let root = conn.setup().roots[screen].root;
        let was = conn.query_pointer(root).map_err(|e| e.to_string())?.reply().map_err(|e| e.to_string())?;
        let worked = work();
        // The program must have the click before the mouse is gone again.
        std::thread::sleep(std::time::Duration::from_millis(12));
        conn.warp_pointer(x11rb::NONE, root, 0, 0, 0, 0, was.root_x, was.root_y).map_err(|e| e.to_string())?;
        done(&conn)?;
        worked
    }

    pub fn move_mouse(&self, nx: f64, ny: f64) -> Result<(), String> {
        let (x, y) = keys::denormalize(nx, ny, self.width, self.height);
        let (conn, screen_num) = RustConnection::connect(None).map_err(|e| e.to_string())?;
        let root = conn.setup().roots[screen_num].root;
        conn.warp_pointer(
            x11rb::NONE,
            root,
            0,
            0,
            0,
            0,
            x.round() as i16,
            y.round() as i16,
        )
        .map_err(|e| e.to_string())?;
        done(&conn)
    }

    pub fn click(&self, nx: f64, ny: f64, button: &str, double: bool) -> Result<(), String> {
        self.move_mouse(nx, ny)?;
        let (conn, _) = RustConnection::connect(None).map_err(|e| e.to_string())?;
        let b = keys::mouse_button_x11(button);
        let times = if double { 2 } else { 1 };
        for i in 0..times {
            conn.xtest_fake_input(x11rb::protocol::xproto::BUTTON_PRESS_EVENT, b, 0, x11rb::NONE, 0, 0, 0)
                .map_err(|e| e.to_string())?;
            done(&conn)?;
            std::thread::sleep(std::time::Duration::from_millis(25));
            conn.xtest_fake_input(x11rb::protocol::xproto::BUTTON_RELEASE_EVENT, b, 0, x11rb::NONE, 0, 0, 0)
                .map_err(|e| e.to_string())?;
            done(&conn)?;
            if i + 1 < times {
                std::thread::sleep(std::time::Duration::from_millis(55));
            }
        }
        Ok(())
    }

    pub fn drag(&self, x1: f64, y1: f64, x2: f64, y2: f64) -> Result<(), String> {
        let (sx, sy) = keys::denormalize(x1, y1, self.width, self.height);
        let (ex, ey) = keys::denormalize(x2, y2, self.width, self.height);
        let status = Command::new("xdotool")
            .args([
                "mousemove",
                &format!("{}", sx.round() as i32),
                &format!("{}", sy.round() as i32),
                "mousedown",
                "1",
                "mousemove",
                "--sync",
                &format!("{}", ex.round() as i32),
                &format!("{}", ey.round() as i32),
                "mouseup",
                "1",
            ])
            .status()
            .map_err(|e| format!("xdotool başarısız: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("X11 sürükleme başarısız.".into())
        }
    }

    pub fn scroll(&self, nx: f64, ny: f64, _dx: i32, dy: i32) -> Result<(), String> {
        self.move_mouse(nx, ny)?;
        let btn = if dy > 0 { "5" } else { "4" };
        let steps = dy.unsigned_abs().max(1).min(20);
        let status = Command::new("xdotool")
            .args(["click", "--repeat", &steps.to_string(), btn])
            .status()
            .map_err(|e| format!("xdotool başarısız: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("X11 kaydırma başarısız.".into())
        }
    }

    pub fn type_text(&self, text: &str) -> Result<(), String> {
        let status = Command::new("xdotool")
            .args(["type", "--clearmodifiers", "--delay", "12", "--", text])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("xdotool başarısız: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("X11 yazma başarısız.".into())
        }
    }

    pub fn press_keys(&self, raw_keys: &[String]) -> Result<(), String> {
        let tokens = keys::expand_key_tokens(raw_keys);
        if tokens.is_empty() {
            return Err("Tuş belirtilmedi.".into());
        }
        let mapped: Vec<String> = tokens
            .into_iter()
            .map(|k| match k.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => "ctrl".into(),
                "alt" | "option" => "alt".into(),
                "super" | "meta" | "win" | "cmd" => "super".into(),
                "enter" | "return" => "Return".into(),
                "esc" | "escape" => "Escape".into(),
                "backspace" => "BackSpace".into(),
                "delete" => "Delete".into(),
                "space" => "space".into(),
                "tab" => "Tab".into(),
                other => other.to_owned(),
            })
            .collect();
        let combo = mapped.join("+");
        let status = Command::new("xdotool")
            .args(["key", "--clearmodifiers", &combo])
            .status()
            .map_err(|e| format!("xdotool başarısız: {e}"))?;
        if status.success() {
            Ok(())
        } else {
            Err("X11 kısayolu başarısız.".into())
        }
    }
}
