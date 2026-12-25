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
                    "calc" => &["org.kde.kcalc", "org.gnome.Calculator"],
                    "editor" => &["org.kde.kwrite", "org.kde.kate", "org.gnome.TextEditor"],
                    "files" => &["org.kde.dolphin", "org.gnome.Nautilus"],
                    "settings" => &["systemsettings", "org.kde.systemsettings"],
                    "browser" => &["firefox-esr", "firefox", "org.mozilla.firefox"],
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
                        return run(
                            "qdbus6",
                            &[
                                "org.kde.kglobalaccel",
                                path,
                                "org.kde.kglobalaccel.Component.invokeShortcut",
                                shortcut,
                            ],
                        );
                    }
                };
                for id in ids {
                    if gio::DesktopAppInfo::new(&format!("{id}.desktop")).is_some() {
                        return run("gtk-launch", &[id]);
                    }
                }
                Err("Uygulama bulunamadı.".into())
            }
        }
    }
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
