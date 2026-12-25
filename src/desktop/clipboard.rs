//! A text lent to the clipboard for one paste, and what was there given back.
use std::io::Read;
use wl_clipboard_rs::{
    copy::{self, MimeSource, MimeType, Options, Source},
    paste::{self, ClipboardType, Seat},
};

/// Leaves it out of the history of what was copied.
const HINT: &str = "x-kde-passwordManagerHint";
const LARGEST: u64 = 32 * 1024 * 1024;

pub struct Lent {
    text: String,
    before: Vec<(String, Vec<u8>)>,
}

fn read(kind: &str) -> Option<Vec<u8>> {
    let (pipe, _) = paste::get_contents(ClipboardType::Regular, Seat::Unspecified, paste::MimeType::Specific(kind)).ok()?;
    let mut bytes = Vec::new();
    pipe.take(LARGEST).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn put(sources: Vec<(String, Vec<u8>)>) -> Result<(), String> {
    let sources = sources.into_iter().map(|(kind, bytes)| MimeSource { source: Source::Bytes(bytes.into()), mime_type: MimeType::Specific(kind) });
    Options::new().copy_multi(sources.collect()).map_err(|e| format!("Pano kullanılamadı: {e}"))
}

pub fn lend(text: &str) -> Result<Lent, String> {
    let kinds = paste::get_mime_types_ordered(ClipboardType::Regular, Seat::Unspecified).unwrap_or_default();
    let before = kinds.into_iter().filter_map(|kind| read(&kind).map(|bytes| (kind, bytes))).collect();
    let mut sources: Vec<_> = ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING", "STRING", "TEXT"]
        .iter()
        .map(|kind| (kind.to_string(), text.as_bytes().to_vec()))
        .collect();
    sources.push((HINT.into(), b"secret".to_vec()));
    put(sources)?;
    Ok(Lent { text: text.to_owned(), before })
}

impl Lent {
    pub fn give_back(self) -> Result<(), String> {
        // The person may have copied something meanwhile, and that stays.
        if read(HINT).as_deref() != Some(b"secret") || read("text/plain;charset=utf-8").as_deref() != Some(self.text.as_bytes()) {
            return Ok(());
        }
        if self.before.is_empty() {
            return copy::clear(copy::ClipboardType::Regular, copy::Seat::All).map_err(|e| e.to_string());
        }
        put(self.before)
    }
}
