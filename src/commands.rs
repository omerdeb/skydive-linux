use crate::desktop;
use gio::prelude::*;
use regex::Regex;
use std::process::Command;
pub type Reply = Result<String, String>;
pub const LIST: &[(&str, &str, &str)] = &[
    (
        "calc",
        "Hesap makinesini aç",
        "hesap makinesi aç|hesap makinesini aç|kalkülatör aç",
    ),
    (
        "editor",
        "Metin düzenleyiciyi aç",
        "not defterini aç|metin düzenleyiciyi aç|kate aç|kwrite aç",
    ),
    (
        "files",
        "Dosyaları aç",
        "dosyalar aç|dosyaları aç|dosya yöneticisini aç|dolphin aç",
    ),
    (
        "settings",
        "Ayarları aç",
        "ayarları aç|sistem ayarlarını aç",
    ),
    (
        "browser",
        "Firefox'u aç",
        "firefox aç|firefoxu aç|tarayıcı aç|tarayıcıyı aç",
    ),
    ("time", "Saati söyle", "saat kaç|saati söyle|şu an saat kaç"),
    (
        "date",
        "Tarihi söyle",
        "tarih ne|bugün ayın kaçı|tarihi söyle",
    ),
    ("mute", "Sesi kapat", "sessize al|sesi kapat|sesi kes"),
    ("unmute", "Sesi aç", "sesi aç|sessizden çık"),
    (
        "overview",
        "Pencereleri göster",
        "pencereleri göster|genel görünüm|genel görünümü aç",
    ),
    (
        "next",
        "Sonraki masaüstüne geç",
        "sonraki masaüstüne geç|sağdaki masaüstüne geç",
    ),
    (
        "prev",
        "Önceki masaüstüne geç",
        "önceki masaüstüne geç|soldaki masaüstüne geç",
    ),
    (
        "screenshot",
        "Ekran görüntüsü al",
        "ekran görüntüsü al|ekran resmi çek|ekran görüntüsü çek",
    ),
];
#[derive(Clone, Debug)]
pub enum Action {
    Basic(usize),
    Volume(u8),
    Control(crate::access::Target),
}
impl Action {
    pub fn label(&self) -> String {
        match self {
            Self::Basic(i) => LIST[*i].1.into(),
            Self::Volume(v) => format!("Sesi %{v} yap"),
            Self::Control(t) => t.label(),
        }
    }
    /// What is done by the desktop itself where it is not Plasma.
    pub fn desktop_work(&self) -> Option<&'static str> {
        let Self::Basic(i) = self else { return None };
        ["next", "prev", "overview"].into_iter().find(|w| *w == LIST[*i].0)
    }
    pub fn run(&self) -> Reply {
        match self {
            Self::Control(t) => return t.apply(),
            Self::Volume(v) => {
                return run(
                    "pactl",
                    &["set-sink-volume", "@DEFAULT_SINK@", &format!("{v}%")],
                )
            }
            Self::Basic(i) => {
                let key = LIST[*i].0;
                let ids: &[&str] = match key {
                    "calc" => desktop::CALCULATORS,
                    "editor" => desktop::EDITORS,
                    "files" => desktop::FILES,
                    "settings" => desktop::SETTINGS,
                    "browser" => desktop::BROWSERS,
                    "screenshot" if !desktop::is_desktop("KDE") => return screenshot(),
                    "time" | "date" => {
                        return run(
                            "date",
                            &[if key == "time" {
                                "+Saat %H:%M"
                            } else {
                                "+Bugün %d.%m.%Y"
                            }],
                        )
                    }
                    "mute" | "unmute" => {
                        return run(
                            "pactl",
                            &[
                                "set-sink-mute",
                                "@DEFAULT_SINK@",
                                if key == "mute" { "1" } else { "0" },
                            ],
                        )
                    }
                    // KGlobalAccel mappings adapted from Utter, see NOTICE.
                    _ => {
                        let (path, shortcut) = match key {
                            "next" => ("/component/kwin", "Switch to Next Desktop"),
                            "prev" => ("/component/kwin", "Switch to Previous Desktop"),
                            "overview" => ("/component/kwin", "Overview"),
                            "screenshot" => (
                                "/component/org_kde_spectacle_desktop",
                                "RectangularRegionScreenShot",
                            ),
                            _ => return Err("Geçersiz komut.".into()),
                        };
                        // The names of `qdbus` differ from one system to the next, so the bus is asked directly.
                        let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).map_err(|e| e.to_string())?;
                        return bus
                            .call_sync(Some("org.kde.kglobalaccel"), path, "org.kde.kglobalaccel.Component", "invokeShortcut", Some(&(shortcut,).to_variant()), None, gio::DBusCallFlags::NONE, 5000, gio::Cancellable::NONE)
                            .map(|_| "İstek gönderildi.".into())
                            .map_err(|_| "İşlem gerçekleştirilemedi.".into());
                    }
                };
                let app = desktop::first_of(ids).ok_or("Uygulama bulunamadı.")?;
                app.launch(&[], gio::AppLaunchContext::NONE).map_err(|e| format!("Uygulama başlatılamadı: {e}"))?;
                Ok("İstek gönderildi.".into())
            }
        }
    }
}
/// The person chooses the part of the screen, with what their desktop has for it.
fn screenshot() -> Reply {
    let known: [&[&str]; 4] = [&["xfce4-screenshooter", "-r"], &["mate-screenshot", "-a"], &["gnome-screenshot", "-a"], &["cinnamon-screenshot", "-a"]];
    if let Some(command) = known.iter().find(|c| glib::find_program_in_path(c[0]).is_some()) {
        return Command::new(command[0]).args(&command[1..]).spawn().map(|_| "İstek gönderildi.".into()).map_err(|e| e.to_string());
    }
    let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).map_err(|e| e.to_string())?;
    let options = glib::VariantDict::new(None);
    options.insert("interactive", true);
    bus.call_sync(
        Some("org.freedesktop.portal.Desktop"),
        "/org/freedesktop/portal/desktop",
        "org.freedesktop.portal.Screenshot",
        "Screenshot",
        Some(&glib::Variant::tuple_from_iter(["".to_variant(), options.end()])),
        None,
        gio::DBusCallFlags::NONE,
        5000,
        gio::Cancellable::NONE,
    )
    .map(|_| "İstek gönderildi.".into())
    .map_err(|_| "Bu masaüstünde ekran görüntüsü aracı bulunamadı.".into())
}
fn run(name: &str, args: &[&str]) -> Reply {
    let out = Command::new(name)
        .args(args)
        .output()
        .map_err(|_| format!("{name} çalıştırılamadı."))?;
    if !out.status.success() {
        return Err("İşlem gerçekleştirilemedi.".into());
    }
    let msg = String::from_utf8_lossy(&out.stdout).trim().to_string();
    Ok(if msg.is_empty() {
        "İstek gönderildi.".into()
    } else {
        msg
    })
}
pub fn norm(t: &str) -> String {
    t.replace('İ', "i")
        .to_lowercase()
        .replace('ı', "i")
        .replace(['’', '\''], "")
        .trim_matches(&[' ', '.', ',', '?', '!'][..])
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
pub fn plan(t: &str) -> Result<Vec<Action>, String> {
    if let Some(target) = crate::access::parse(t)? {
        return Ok(vec![Action::Control(target)]);
    }
    let s = norm(t);
    let split = Regex::new(",? (ve sonra|ve|ardindan|sonra) ").unwrap();
    let mut steps = vec![];
    for part in split.split(&s) {
        if steps.len() >= 5 {
            return Err("En fazla beş adım.".into());
        }
        let p = part
            .trim_start_matches("lütfen ")
            .trim_end_matches(" lütfen")
            .replace(" uygulamasini aç", " aç")
            .replace(" başlat", " aç");
        let p = if let Some(app) = p.strip_prefix("aç ") {
            format!("{app} aç")
        } else {
            p
        };
        if let Some(i) = LIST
            .iter()
            .position(|v| v.2.split('|').any(|x| norm(x) == p))
        {
            steps.push(Action::Basic(i))
        } else if let Some(c) =
            Regex::new("^(?:sesi|ses seviyesini) (?:yüzde |% ?)([0-9]{1,3}) yap$")
                .unwrap()
                .captures(&p)
        {
            let v: u8 = c[1].parse().map_err(|_| "Ses seviyesi 0–100 olmalı.")?;
            if v > 100 {
                return Err("Ses seviyesi 0–100 olmalı.".into());
            }
            steps.push(Action::Volume(v))
        } else {
            return Err(
                "Yerleşik komut bulunamadı. Serbest metin için menüden model seçin.".into(),
            );
        }
    }
    Ok(steps)
}
