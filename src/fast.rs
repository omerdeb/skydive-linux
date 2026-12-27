//! What is done at once on this computer, without a model. Only what is certain: anything else is for the model.
use crate::commands::{self, norm, Action};
use gio::prelude::*;

#[derive(Debug)]
pub enum Job {
    Steps(Vec<Action>),
    OpenApp { id: String, name: String },
    OpenUrl { url: String, name: String },
    /// A thing the desktop does to the window in front.
    Window { work: &'static str, done: &'static str },
    CloseWindow,
    Media { method: &'static str, done: &'static str },
    Answer(String),
}

const SITES: &[(&str, &str, &str)] = &[
    ("youtube", "YouTube", "https://www.youtube.com"),
    ("google", "Google", "https://www.google.com"),
    ("github", "GitHub", "https://github.com"),
    ("gmail", "Gmail", "https://mail.google.com"),
    ("twitter", "X", "https://x.com"),
    ("instagram", "Instagram", "https://www.instagram.com"),
    ("whatsapp", "WhatsApp", "https://web.whatsapp.com"),
    ("reddit", "Reddit", "https://www.reddit.com"),
    ("twitch", "Twitch", "https://www.twitch.tv"),
    ("netflix", "Netflix", "https://www.netflix.com"),
    ("chatgpt", "ChatGPT", "https://chatgpt.com"),
    ("claude", "Claude", "https://claude.ai"),
    ("vikipedi", "Vikipedi", "https://tr.wikipedia.org"),
    ("wikipedia", "Wikipedia", "https://en.wikipedia.org"),
];

const SEARCHES: &[(&str, &str, &str)] = &[
    ("youtube", "YouTube", "https://www.youtube.com/results?search_query="),
    ("google", "Google", "https://www.google.com/search?q="),
    ("github", "GitHub", "https://github.com/search?q="),
    ("vikipedi", "Vikipedi", "https://tr.wikipedia.org/w/index.php?search="),
    ("wikipedia", "Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
    ("amazon", "Amazon", "https://www.amazon.com.tr/s?k="),
];

const WINDOW: &[(&str, &str, &str)] = &[
    ("pencereyi kucult|kucult|minimize|minimize the window", "minimize", "Pencere küçültüldü."),
    ("pencereyi buyut|tam ekran yap|maximize|maximize the window", "maximize", "Pencere büyütüldü."),
    ("pencereyi sola yasla|sola yasla|snap left", "halfLeft", "Pencere sola yaslandı."),
    ("pencereyi saga yasla|saga yasla|snap right", "halfRight", "Pencere sağa yaslandı."),
    ("masaustunu goster|show the desktop|show desktop", "showDesktop", "Masaüstü gösteriliyor."),
];

const MEDIA: &[(&str, &str, &str)] = &[
    ("muzigi durdur|videoyu durdur|sarkiyi durdur|duraklat|pause|pause the music", "Pause", "Duraklatıldı."),
    ("muzigi devam ettir|videoyu devam ettir|sarkiyi devam ettir|devam ettir|muzigi baslat|resume|play the music", "Play", "Oynatılıyor."),
    ("sonraki sarki|sonraki sarkiya gec|sarkiyi gec|next song|skip this song", "Next", "Sonraki parça."),
    ("onceki sarki|onceki sarkiya don|previous song", "Previous", "Önceki parça."),
];

/// Lower case and without the marks of Turkish, for comparing only.
pub fn plain(text: &str) -> String {
    norm(text).chars().map(|c| match c { 'ğ' => 'g', 'ü' => 'u', 'ş' => 's', 'ö' => 'o', 'ç' => 'c', c => c }).collect()
}

fn without_courtesy(text: &str) -> &str {
    let mut text = text.trim().trim_end_matches(['.', '!', '?', ' ']);
    loop {
        let lower = plain(text);
        let before = text;
        for lead in ["hey skydive", "skydive", "lutfen", "please", "hadi", "can you", "could you"] {
            if lower.starts_with(lead) && lower[lead.len()..].starts_with([' ', ',']) {
                text = text.char_indices().nth(lead.chars().count()).map_or("", |(i, _)| &text[i..]).trim_start_matches([' ', ',']);
                break;
            }
        }
        for tail in ["lutfen", "please"] {
            if lower.ends_with(&format!(" {tail}")) && text == before {
                let keep = text.chars().count().saturating_sub(tail.chars().count());
                text = text.char_indices().nth(keep).map_or(text, |(i, _)| &text[..i]).trim_end();
            }
        }
        if text == before {
            return text;
        }
    }
}

fn pick<'a>(said: &str, list: &'a [(&'a str, &'static str, &'static str)]) -> Option<(&'static str, &'static str)> {
    list.iter().find(|(forms, ..)| forms.split('|').any(|f| f == said)).map(|(_, a, b)| (*a, *b))
}

/// "firefoxu" is "firefox" in the accusative; the whole name is tried first.
fn without_case(name: &str) -> impl Iterator<Item = &str> {
    std::iter::once(name).chain(["yi", "yu", "i", "u"].into_iter().filter_map(move |end| name.strip_suffix(end)).filter(|n| n.chars().count() > 2))
}

fn opened(said: &str) -> Option<Job> {
    let name = said.strip_suffix(" ac").or_else(|| said.strip_prefix("open "))?;
    let name = name.trim_end_matches(" uygulamasini").trim_end_matches(" sitesini").trim_start_matches("the ").trim();
    let apps: Vec<_> = gio::AppInfo::all().into_iter().filter(|a| a.should_show()).collect();
    for name in without_case(name) {
        // Two programs of the same name are a question for someone who sees them.
        let mut same = apps.iter().filter(|a| plain(&a.name()) == name || plain(&a.display_name()) == name);
        if let (Some(app), None) = (same.next(), same.next()) {
            return Some(Job::OpenApp { id: app.id()?.to_string(), name: app.display_name().to_string() });
        }
    }
    without_case(name).find_map(|name| SITES.iter().find(|s| s.0 == name)).map(|(_, name, url)| Job::OpenUrl { url: url.to_string(), name: name.to_string() })
}

fn searched(text: &str) -> Option<Job> {
    let lower = plain(text);
    for (site, name, url) in SEARCHES {
        let words = ["da ", "de ", "'da ", "'de ", "’da ", "’de "].iter().find_map(|end| {
            let lead = format!("{site}{end}");
            let has = text.to_lowercase().starts_with(&lead) && lower.ends_with(" ara");
            has.then(|| text.chars().skip(lead.chars().count()).collect::<String>())
        });
        let words = match words {
            Some(words) => words.trim_end().strip_suffix("ara").or(words.trim_end().strip_suffix("ARA")).map(|w| w.trim().to_owned()),
            None => lower.starts_with(&format!("search {site} for ")).then(|| text.chars().skip(site.len() + 12).collect::<String>().trim().to_owned()),
        };
        if let Some(words) = words.filter(|w| !w.is_empty()) {
            let query: String = url::form_urlencoded::byte_serialize(words.as_bytes()).collect();
            return Some(Job::OpenUrl { url: format!("{url}{query}"), name: format!("{name}: {words}") });
        }
    }
    None
}

pub fn decide(text: &str) -> Option<Job> {
    let text = without_courtesy(text);
    if text.is_empty() || text.chars().count() > 160 {
        return None;
    }
    let said = plain(text);
    if let Some(sum) = sum(&said) {
        return Some(Job::Answer(sum));
    }
    if let Ok(steps) = commands::plan(text) {
        return Some(Job::Steps(steps));
    }
    if let Some((work, done)) = pick(&said, WINDOW) {
        return Some(Job::Window { work, done });
    }
    if ["pencereyi kapat", "close the window", "close this window"].contains(&said.as_str()) {
        return Some(Job::CloseWindow);
    }
    if let Some((method, done)) = pick(&said, MEDIA) {
        return Some(Job::Media { method, done });
    }
    searched(text).or_else(|| opened(&said))
}

/// "12 * (3 + 4) kaç eder"
fn sum(said: &str) -> Option<String> {
    let said = ["kac eder", "kac", "eder", "="].iter().fold(said.trim(), |s, end| s.trim_end().trim_end_matches(end)).trim();
    let said = said.trim_start_matches("what is ").replace("carpi", "*").replace("arti", "+").replace("eksi", "-").replace("bolu", "/");
    let said = said.replace(['×', 'x'], "*").replace('÷', "/").replace(',', ".");
    let is_sum = said.chars().all(|c| c.is_ascii_digit() || " .+-*/()".contains(c)) && said.trim_start_matches(['-', ' ']).contains(['+', '-', '*', '/']);
    if !is_sum || !said.contains(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let letters: Vec<char> = said.chars().filter(|c| !c.is_whitespace()).collect();
    let mut at = 0;
    let value = terms(&letters, &mut at).filter(|v| v.is_finite() && at == letters.len())?;
    let text = format!("{:.6}", value);
    Some(text.trim_end_matches('0').trim_end_matches('.').replace('.', ","))
}

fn terms(s: &[char], at: &mut usize) -> Option<f64> {
    let mut value = factors(s, at)?;
    while let Some(sign) = s.get(*at).filter(|c| "+-".contains(**c)) {
        *at += 1;
        let next = factors(s, at)?;
        value = if *sign == '+' { value + next } else { value - next };
    }
    Some(value)
}

fn factors(s: &[char], at: &mut usize) -> Option<f64> {
    let mut value = atom(s, at)?;
    while let Some(sign) = s.get(*at).filter(|c| "*/".contains(**c)) {
        *at += 1;
        let next = atom(s, at)?;
        value = if *sign == '*' { value * next } else { value / next };
    }
    Some(value)
}

fn atom(s: &[char], at: &mut usize) -> Option<f64> {
    match s.get(*at)? {
        '-' => {
            *at += 1;
            Some(-atom(s, at)?)
        }
        '(' => {
            *at += 1;
            let value = terms(s, at)?;
            (s.get(*at) == Some(&')')).then(|| *at += 1)?;
            Some(value)
        }
        _ => {
            let from = *at;
            while s.get(*at).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
                *at += 1;
            }
            s[from..*at].iter().collect::<String>().parse().ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums() {
        assert_eq!(sum("12*(3+4) kac eder").as_deref(), Some("84"));
        assert_eq!(sum("10 / 4").as_deref(), Some("2,5"));
        assert_eq!(sum("5 carpi 6").as_deref(), Some("30"));
        assert_eq!(sum("-3 + 5").as_deref(), Some("2"));
        for no in ["1/0", "12", "-7", "2024", "(3+4", "3++", "kac eder"] {
            assert_eq!(sum(no), None, "{no}");
        }
    }

    #[test]
    fn searches_and_sites() {
        let url = |t: &str| match decide(t) {
            Some(Job::OpenUrl { url, .. }) => url,
            other => panic!("{t}: {other:?}"),
        };
        assert_eq!(url("YouTube'da lofi müzik ara"), "https://www.youtube.com/results?search_query=lofi+m%C3%BCzik");
        assert_eq!(url("lütfen Google'da hava durumu ara."), "https://www.google.com/search?q=hava+durumu");
        assert_eq!(url("search github for rust gtk"), "https://github.com/search?q=rust+gtk");
        assert_eq!(url("Hey Skydive, vikipedi aç"), "https://tr.wikipedia.org");
    }

    #[test]
    fn windows_and_media() {
        assert!(matches!(decide("Pencereyi küçült"), Some(Job::Window { work: "minimize", .. })));
        assert!(matches!(decide("sonraki şarkı lütfen"), Some(Job::Media { method: "Next", .. })));
        assert!(matches!(decide("pencereyi kapat"), Some(Job::CloseWindow)));
    }

    #[test]
    fn the_rest_is_for_the_model() {
        for t in ["ne haber dostum", "github sayfasını açıp son repomu özetle", "youtube'daki ilk videoyu aç", "bana şiir yaz", "", "şunu sil"] {
            assert!(decide(t).is_none(), "{t}");
        }
    }
}
