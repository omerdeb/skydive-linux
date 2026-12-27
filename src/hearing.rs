//! What was said into an open microphone: the name, a word that stops, an answer to a question, or nothing for us.
use crate::fast::plain;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Said {
    Stop,
    Yes,
    No,
}

fn words(text: &str) -> Vec<String> {
    plain(text).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_owned).collect()
}

/// How many letters are other ones.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut before = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let here = row[j + 1];
            row[j + 1] = (before + usize::from(x != *y)).min(here + 1).min(row[j] + 1);
            before = here;
        }
    }
    row[b.len()]
}

/// What follows the name, empty when only the name was said. The name counts only at the start: talking about it is not calling it.
pub fn after_name(text: &str, names: &[String]) -> Option<String> {
    let heard = words(text);
    // The recognizer writes it as it sounds too.
    let spoken = names.iter().map(|n| words(n).concat()).flat_map(|n| [n.replace("skydive", "skaydayv"), n]);
    let mut best: Option<(usize, usize)> = None;
    for name in spoken.filter(|n| n.chars().count() >= 4) {
        let allowed = if name.chars().count() >= 7 { 2 } else { 1 };
        for count in 1..=heard.len().min(4) {
            let far = distance(&heard[..count].concat(), &name);
            // Of two as near, the longer: "Hey Skydive".
            if far <= allowed && best.is_none_or(|(d, c)| (far, usize::MAX - count) < (d, usize::MAX - c)) {
                best = Some((far, count));
            }
        }
    }
    let (_, count) = best?;
    let mut left = count;
    let mut inside = false;
    for (i, c) in text.char_indices() {
        if c.is_alphanumeric() {
            if !inside && left == 0 {
                return Some(text[i..].trim().to_owned());
            }
            inside = true;
        } else if inside && !matches!(c, '\'' | '’') {
            inside = false;
            left -= 1;
        }
    }
    Some(String::new())
}

/// Only words that are nothing but that: "sesi durdur" is a request.
pub fn said(text: &str) -> Option<Said> {
    let words = words(text).join(" ");
    // To stop for nothing does no harm, so one letter may be wrong there. To agree for nothing does.
    if ["durdur", "iptal", "vazgec"].iter().any(|w| distance(&words, w) == 1) {
        return Some(if words.starts_with("dur") { Said::Stop } else { Said::No });
    }
    match words.as_str() {
        "dur" | "durun" | "durdur" | "durdurun" | "dur dur" | "tamam dur" | "yeter" | "stop" | "stop it" | "halt" => Some(Said::Stop),
        "evet" | "onayla" | "onayliyorum" | "evet onayla" | "evet onayliyorum" | "yes" | "confirm" | "yes confirm" => Some(Said::Yes),
        "hayir" | "iptal" | "iptal et" | "vazgec" | "vazgectim" | "onaylama" | "hayir iptal" | "no" | "cancel" => Some(Said::No),
        _ => None,
    }
}

/// A yes to the question whether to send, and to no other.
pub fn says_send(text: &str) -> bool {
    matches!(words(text).join(" ").as_str(), "gonder" | "gonderin" | "evet gonder" | "send" | "send it" | "yes send it")
}

/// What the recognizer makes up out of a noise.
pub fn is_noise(text: &str) -> bool {
    let words = words(text).join(" ");
    words.chars().count() < 3
        || ["altyazi", "izlediginiz icin", "abone olmayi", "thanks for watching", "thank you for watching", "subtitles by"].iter().any(|n| words.contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_is_heard_at_the_start_only() {
        let names = ["Skydive".to_owned(), "Hey Skydive".to_owned()];
        for (text, rest) in [
            ("Skydive, YouTube'u aç.", "YouTube'u aç."),
            ("Sky dive YouTube'u aç", "YouTube'u aç"),
            ("Hey Skydive! Saat kaç?", "Saat kaç?"),
            ("Skaydayv müziği durdur", "müziği durdur"),
            ("Skydive.", ""),
        ] {
            assert_eq!(after_name(text, &names).as_deref(), Some(rest), "{text}");
        }
        for text in ["Dün Skydive ile uğraştım", "YouTube'u aç", "Sky", "Bu akşam ne yapıyoruz", ""] {
            assert_eq!(after_name(text, &names), None, "{text}");
        }
    }

    #[test]
    fn only_a_whole_answer_is_one() {
        assert_eq!(said("Dur!"), Some(Said::Stop));
        assert_eq!(said("Durun."), Some(Said::Stop));
        assert_eq!(said("Evet, onaylıyorum."), Some(Said::Yes));
        assert_eq!(said("İptal"), Some(Said::No));
        assert_eq!(said("İptao."), Some(Said::No));
        assert_eq!(said("Emet"), None);
        for text in ["Müziği durdur", "Evet ama önce kaydet", "Onayla butonuna bas", ""] {
            assert_eq!(said(text), None, "{text}");
        }
        for text in ["Gönder.", "Evet, gönder", "Send it."] {
            assert!(says_send(text) && said(text).is_none(), "{text}");
        }
        for text in ["Gönderme", "Bunu Ayşe'ye gönder", "Don't send it", "Send it tomorrow", ""] {
            assert!(!says_send(text), "{text}");
        }
        assert!(is_noise("Altyazı M.K.") && is_noise("Hı") && !is_noise("Saat kaç?"));
    }
}
