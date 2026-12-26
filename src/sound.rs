//! The sound of the computer is turned down while the person speaks, so that the microphone hears them, and given back after.
use serde_json::Value;
use std::{path::PathBuf, process::Command};

fn pactl(args: &[&str]) -> Option<String> {
    let out = Command::new("pactl").args(args).output().ok().filter(|o| o.status.success())?;
    String::from_utf8(out.stdout).ok()
}

fn list(what: &str) -> Vec<Value> {
    pactl(&["--format=json", "list", what]).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// Something other than our own voice is heard.
pub fn is_playing() -> bool {
    list("sink-inputs").iter().any(|i| i["corked"] == false && i["mute"] != true)
}

/// What was lowered, for when we end before it is given back.
fn record() -> PathBuf {
    let state = std::env::var_os("XDG_STATE_HOME").map_or_else(|| glib::home_dir().join(".local/state"), PathBuf::from);
    state.join("skydive-linux/volume")
}

/// The volume of the output in use, when lowering it helps: in headphones the microphone does not hear it.
fn output() -> Option<(String, u32)> {
    let name = pactl(&["get-default-sink"])?.trim().to_owned();
    let sink = list("sinks").into_iter().find(|s| s["name"] == name.as_str())?;
    let kind = format!("{} {}", sink["active_port"], sink["properties"]["device.form_factor"]).to_lowercase();
    if sink["mute"] == true || kind.contains("head") {
        return None;
    }
    let volume = sink["volume"].as_object()?.values().next()?["value"].as_u64()? as u32;
    Some((name, volume))
}

pub fn lower() {
    if record().exists() || !is_playing() {
        return;
    }
    let Some((name, volume)) = output() else { return };
    let low = volume / 5;
    // Written down before it is touched: it must never stay low.
    let _ = std::fs::create_dir_all(record().parent().unwrap());
    if std::fs::write(record(), format!("{name}\n{volume}\n{low}")).is_ok() {
        pactl(&["set-sink-volume", &name, &low.to_string()]);
    }
}

/// Unless the person changed it meanwhile.
pub fn give_back() {
    let Ok(text) = std::fs::read_to_string(record()) else { return };
    let mut lines = text.lines();
    if let (Some(name), Some(volume), Some(low)) = (lines.next(), lines.next(), lines.next().and_then(|l| l.parse::<i64>().ok())) {
        let now = list("sinks").into_iter().find(|s| s["name"] == name).and_then(|s| s["volume"].as_object()?.values().next()?["value"].as_i64());
        if now.is_some_and(|now| (now - low).abs() < 700) {
            pactl(&["set-sink-volume", name, volume]);
        }
    }
    let _ = std::fs::remove_file(record());
}
