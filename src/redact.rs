use regex::Regex;
use std::sync::OnceLock;

const SECRET_ENV_VARS: &[&str] = &[
    "OPENROUTER_API_KEY",
    "OPENAI_API_KEY",
    "ANTHROPIC_API_KEY",
    "GEMINI_API_KEY",
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "SKYDIVE_API_KEY",
];

fn patterns() -> &'static Vec<Regex> {
    static RE: OnceLock<Vec<Regex>> = OnceLock::new();
    RE.get_or_init(|| {
        vec![
            Regex::new(r"(?i)sk-[a-z0-9_-]{16,}").unwrap(),
            Regex::new(r"(?i)bearer\s+[a-z0-9._/+=-]{16,}").unwrap(),
            Regex::new(r#"(?i)(x-api-key|api[_-]?key|apikey|access_token)\s*[:=]\s*[^\s,;"']{10,}"#)
                .unwrap(),
            Regex::new(r"(?i)(https?://[^/\s:@]+):[^/\s@]+@").unwrap(),
        ]
    })
}

pub fn scrub(input: &str) -> String {
    let mut s = input.to_owned();
    for name in SECRET_ENV_VARS {
        if let Ok(key) = std::env::var(name) {
            let trimmed = key.trim();
            if trimmed.len() >= 8 {
                s = s.replace(trimmed, "[redacted]");
            }
        }
    }
    let pats = patterns();
    s = pats[0].replace_all(&s, "[redacted]").into_owned();
    s = pats[1].replace_all(&s, "Bearer [redacted]").into_owned();
    s = pats[2].replace_all(&s, "$1=[redacted]").into_owned();
    s = pats[3].replace_all(&s, "$1:[redacted]@").into_owned();
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_tokens_and_urls() {
        assert_eq!(scrub("sk-12345678901234567890"), "[redacted]");
        assert_eq!(
            scrub("Authorization: Bearer abcdefghijklmnopqrstuvwxyz1234"),
            "Authorization: Bearer [redacted]"
        );
        assert_eq!(
            scrub("x-api-key: supersecretvalue12345"),
            "x-api-key=[redacted]"
        );
        assert_eq!(
            scrub("https://alice:hunter2secret@example.com/path"),
            "https://alice:[redacted]@example.com/path"
        );
    }
}
