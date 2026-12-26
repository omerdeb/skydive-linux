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

fn is_headphones(sink: &Value) -> bool {
    let props = &sink["properties"];
    let port_or_meta = [
        sink["active_port"].as_str(),
        props["device.form_factor"].as_str(),
        props["device.icon_name"].as_str(),
    ]
    .into_iter()
    .flatten()
    .map(str::to_lowercase);
    if port_or_meta.into_iter().any(|s| s.contains("head")) {
        return true;
    }
    [sink["description"].as_str(), sink["name"].as_str()]
        .into_iter()
        .flatten()
        .map(str::to_lowercase)
        .any(|s| ["headphone", "headset", "earbud", "airpod"].iter().any(|w| s.contains(w)))
}

fn has_volume(volume: &Value) -> bool {
    match volume.as_object() {
        Some(channels) if !channels.is_empty() => channels.values().any(|v| v["value"].as_u64().unwrap_or(0) > 0),
        _ => true,
    }
}

fn is_ignored_input(input: &Value) -> bool {
    let props = &input["properties"];
    ["application.name", "application.process.binary", "node.name"]
        .into_iter()
        .filter_map(|k| props[k].as_str())
        .map(str::to_lowercase)
        .any(|v| matches!(v.as_str(), "speech-dispatcher-dummy" | "sd_dummy" | "skydive-linux" | "spd-say"))
}

fn sink_is_audible_to_mic(sink: &Value) -> bool {
    sink["mute"] != true
        && sink["state"].as_str().is_none_or(|s| s.eq_ignore_ascii_case("running"))
        && has_volume(&sink["volume"])
        && !is_headphones(sink)
}

fn is_playing_from(inputs: &[Value], sinks: &[Value]) -> bool {
    inputs.iter().any(|i| {
        if i["corked"] != false || i["mute"] == true || !has_volume(&i["volume"]) || is_ignored_input(i) {
            return false;
        }
        if sinks.is_empty() {
            return true;
        }
        sinks
            .iter()
            .find(|s| s["index"] == i["sink"])
            .is_some_and(sink_is_audible_to_mic)
    })
}

/// Something other than our own voice is heard by the microphone.
pub fn is_playing() -> bool {
    is_playing_from(&list("sink-inputs"), &list("sinks"))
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
    if sink["mute"] == true || is_headphones(&sink) {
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

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sink(index: u64, name: &str, state: &str, mute: bool, port: &str, form_factor: &str, desc: &str, vol: u64) -> Value {
        json!({
            "index": index,
            "name": name,
            "state": state,
            "mute": mute,
            "active_port": port,
            "description": desc,
            "volume": { "front-left": { "value": vol } },
            "properties": { "device.form_factor": form_factor }
        })
    }

    fn input(sink_idx: u64, corked: bool, mute: bool, app: &str, bin: &str, node: &str, vol: u64) -> Value {
        json!({
            "sink": sink_idx,
            "corked": corked,
            "mute": mute,
            "volume": { "front-left": { "value": vol } },
            "properties": {
                "application.name": app,
                "application.process.binary": bin,
                "node.name": node
            }
        })
    }

    #[test]
    fn ignores_headset_and_dummy_streams() {
        let g733 = sink(
            61,
            "alsa_output.usb-Logitech_G733_Gaming_Headset_0000000000000000-00.analog-stereo",
            "RUNNING",
            false,
            "analog-output",
            "headset",
            "G733 Gaming Headset Analog Stereo",
            65536,
        );
        let inputs = vec![
            input(61, false, false, "Discord", "", "discord-playback", 65536),
            input(61, false, false, "speech-dispatcher-dummy", "sd_dummy", "speech-dispatcher-dummy", 65536),
        ];
        assert!(!is_playing_from(&inputs, &[g733]));
    }

    #[test]
    fn ignores_headphones_active_port() {
        let phones = sink(10, "alsa_output.pci-0000_00_1f.3.analog-stereo", "RUNNING", false, "analog-output-headphones", "internal", "Built-in Audio", 65536);
        let firefox = vec![input(10, false, false, "Firefox", "firefox", "Firefox", 65536)];
        assert!(!is_playing_from(&firefox, &[phones]));
    }

    #[test]
    fn ignores_dummy_even_on_speakers() {
        let speaker = sink(1, "alsa_output.pci.analog-stereo", "RUNNING", false, "analog-output-speaker", "speaker", "Speakers", 65536);
        let dummy = vec![input(1, false, false, "speech-dispatcher-dummy", "sd_dummy", "speech-dispatcher-dummy", 65536)];
        assert!(!is_playing_from(&dummy, &[speaker]));
    }

    #[test]
    fn detects_real_audio_on_active_speaker() {
        let speaker = sink(1, "alsa_output.pci.analog-stereo", "RUNNING", false, "analog-output-speaker", "speaker", "Speakers", 65536);
        let firefox = vec![input(1, false, false, "Firefox", "firefox", "Firefox", 65536)];
        assert!(is_playing_from(&firefox, &[speaker]));
    }

    #[test]
    fn ignores_muted_or_suspended_speaker() {
        let muted = sink(1, "alsa_output.pci.analog-stereo", "RUNNING", true, "analog-output-speaker", "speaker", "Speakers", 65536);
        let suspended = sink(1, "alsa_output.pci.analog-stereo", "SUSPENDED", false, "analog-output-speaker", "speaker", "Speakers", 65536);
        let firefox = vec![input(1, false, false, "Firefox", "firefox", "Firefox", 65536)];
        assert!(!is_playing_from(&firefox, &[muted]));
        assert!(!is_playing_from(&firefox, &[suspended]));
    }

    #[test]
    fn ignores_corked_muted_or_silent_input_on_speaker() {
        let speaker = sink(1, "alsa_output.pci.analog-stereo", "RUNNING", false, "analog-output-speaker", "speaker", "Speakers", 65536);
        assert!(!is_playing_from(&[input(1, true, false, "Firefox", "firefox", "Firefox", 65536)], std::slice::from_ref(&speaker)));
        assert!(!is_playing_from(&[input(1, false, true, "Firefox", "firefox", "Firefox", 65536)], std::slice::from_ref(&speaker)));
        assert!(!is_playing_from(&[input(1, false, false, "Firefox", "firefox", "Firefox", 0)], &[speaker]));
    }
}
