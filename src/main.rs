#![recursion_limit = "256"]
mod access;
mod agent;
#[allow(non_camel_case_types, non_upper_case_globals, dead_code)]
mod at;
mod chatgpt;
mod commands;
mod config;
mod desktop;
#[allow(non_camel_case_types, non_upper_case_globals, dead_code)]
mod ffi;
mod fast;
mod llm;
mod media;
mod mcp;
mod hearing;
mod outside;
mod overlay;
mod person;
mod redact;
mod secrets;
mod shell;
mod sound;
mod theme;
mod tray;
mod tts;
mod ui;
mod voice;

use gtk::prelude::*;
use std::{env, path::PathBuf};

pub fn runtime() -> PathBuf {
    if let Some(root) = env::var_os("SKYDIVE_LINUX_RUNTIME") {
        return PathBuf::from(root);
    }
    let exe = env::current_exe().unwrap();
    let dir = exe.parent().unwrap();
    if dir.ends_with("target/release") || dir.ends_with("target/debug") {
        return dir.parent().unwrap().parent().unwrap().join(".runtime");
    }
    dir.join(".runtime")
}

fn check_portal_iface(iface: &str) -> bool {
    std::process::Command::new("busctl")
        .args([
            "--user",
            "introspect",
            "org.freedesktop.portal.Desktop",
            "/org/freedesktop/portal/desktop",
            iface,
        ])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn run_doctor() -> Result<(), String> {
    let cfg = config::Config::load();
    let model = voice::path().is_file();
    let parec = glib::find_program_in_path("parec").is_some();
    let gst = glib::find_program_in_path("gst-launch-1.0").is_some();
    let wl_copy = glib::find_program_in_path("wl-copy").is_some();
    let spectacle = glib::find_program_in_path("spectacle").is_some();
    let spd_say = glib::find_program_in_path("spd-say").is_some();
    let layer = runtime().join("libgtk-layer-shell.so.0").exists()
        || unsafe { libloading::Library::new("libgtk-layer-shell.so.0") }.is_ok();
    let portal_rd = check_portal_iface("org.freedesktop.portal.RemoteDesktop");
    let portal_sc = check_portal_iface("org.freedesktop.portal.ScreenCast");
    let portal_gs = check_portal_iface("org.freedesktop.portal.GlobalShortcuts");

    let report = serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "session": env::var("XDG_SESSION_TYPE").unwrap_or_default(),
        "desktop": env::var("XDG_CURRENT_DESKTOP").unwrap_or_default(),
        "provider": cfg.provider,
        "model": cfg.model,
        "ready": cfg.is_ready(),
        "whisper_model": model,
        "parec": parec,
        "layer_shell": layer,
        "gst_launch": gst,
        "wl_copy": wl_copy,
        "spectacle": spectacle,
        "spd_say": spd_say,
        "portal_remote_desktop": portal_rd,
        "portal_screen_cast": portal_sc,
        "portal_global_shortcuts": portal_gs,
        "way": desktop::DesktopController::new(None, std::sync::Arc::new(|_| {})).name(),
        "sees_mouse_and_keyboard": person::is_seen(),
    });
    println!("{}", serde_json::to_string_pretty(&report).unwrap());
    if !model || !parec {
        return Err("Ses paketi (Whisper modeli veya parec) eksik.".into());
    }
    Ok(())
}

static IS_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn launch_gui(demo: bool) {
    glib::set_prgname(Some("skydive-linux"));
    glib::set_application_name("Skydive Linux");
    let app = gtk::Application::new(
        Some("io.github.skydive_linux.Studio"),
        if demo || env::var_os("SKYDIVE_TEST_UI").is_some() {
            gio::ApplicationFlags::NON_UNIQUE
        } else {
            Default::default()
        },
    );
    app.connect_activate(move |a| {
        if a.active_window().is_none() && !IS_OPEN.swap(true, std::sync::atomic::Ordering::SeqCst) {
            ui::open(a, demo);
        } else {
            // It was started again: the person looks for it.
            ui::show_settings();
        }
    });
    app.run_with_args(&["skydive-linux"]);
}

fn run() -> Result<(), String> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("--access-worker") => access::worker(),
        Some("--inspect-ui") => access::inspect_worker(&args.collect::<Vec<_>>()),
        Some("--mcp") => mcp::run_stdio()?,
        Some("--mcp-bridge") => outside::bridge(&args.next().unwrap_or_default())?,
        Some("--demo") => launch_gui(true),
        Some("--settings") => {
            if let Some(section) = args.next() {
                env::set_var("SKYDIVE_SETTINGS_SECTION", section);
            }
            launch_gui(false);
        }
        Some("--version") => println!("{}", env!("CARGO_PKG_VERSION")),
        Some("--doctor") => run_doctor()?,
        Some("--plan") => {
            for a in commands::plan(&args.next().unwrap_or_default())? {
                println!("{}", a.label());
            }
        }
        Some("--wav") => {
            let mut m = voice::Engine::load()?;
            let cfg = config::Config::load();
            for f in args {
                let t = std::time::Instant::now();
                let s = m.infer(&voice::wav(&f)?, false, &cfg.language, &cfg.expected_words())?;
                println!("{s}");
                eprintln!("decode {:?}", t.elapsed());
            }
        }
        Some(_) => {
            return Err(
                "skydive-linux [--demo | --settings | --mcp | --doctor | --version | --plan METİN | --wav DOSYA…]"
                    .into(),
            );
        }
        None => launch_gui(false),
    }
    Ok(())
}

fn main() {
    if let Err(msg) = run() {
        eprintln!("{msg}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_commands() {
        for t in [
            "HESAP MAKİNESİNİ AÇ.",
            "Firefox’u aç!",
            "Dosyaları aç",
            "Saat kaç?",
        ] {
            assert_eq!(commands::plan(t).unwrap().len(), 1);
        }
    }

    #[test]
    fn sequence_commands() {
        assert_eq!(
            commands::plan("Dosyaları aç ve sonra saat kaç")
                .unwrap()
                .len(),
            2
        );
    }

    #[test]
    fn reject_unsafe_commands() {
        for t in [
            "",
            "Dosyaları aç ve sil",
            "Firefox aç; ls",
            "Sesi %101 yap",
            "sesi %-1 yap",
            "Sesi kapat ve sesi aç ve sesi aç ve sesi aç ve sesi aç ve saat kaç",
        ] {
            assert!(commands::plan(t).is_err());
        }
    }

    #[test]
    fn audio_format_rejects_non_wav() {
        assert!(voice::wav("Cargo.toml").is_err());
    }
}
