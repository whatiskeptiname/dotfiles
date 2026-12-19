//! The sound outputs and mics the bar's menus list, from pactl's JSON
//! (PipeWire's PulseAudio side). Every output (or mic) is listed, each
//! port its own entry where a device has several (laptop speakers /
//! headphone jack), the active one marked. Icons follow the bar's: the
//! volume cell's format-icons in the bar config, and the mic kinds of
//! mic.sh. share-audio.sh's devices: share_sink is where apps heard in
//! calls play, share_mix is internal, share_mic is your mic plus those apps.

use regex::Regex;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::LazyLock;

pub const BT: &str = "\u{f00af}";
pub const MIC: &str = "\u{f036c}";
pub const SHARE: &str = "\u{f1483}";
pub const SHARE_SINK: &str = "share_sink";
pub const SHARE_MIX: &str = "share_mix";
pub const SHARE_MIC: &str = "share_mic";
/// The keys waybar's pulseaudio module matches against port name + form factor.
const PORT_KEYS: [&str; 9] = ["headphone", "speaker", "hdmi", "headset", "hands-free", "portable", "car", "hifi", "phone"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Out,
    In,
}

impl Direction {
    pub fn kind(self) -> &'static str {
        match self { Direction::Out => "sink", Direction::In => "source" }
    }
    pub fn default_target(self) -> &'static str {
        match self { Direction::Out => "@DEFAULT_SINK@", Direction::In => "@DEFAULT_SOURCE@" }
    }
    pub fn name(self) -> &'static str {
        match self { Direction::Out => "out", Direction::In => "in" }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub label: String,
    /// Pango markup: the mic icons carry a small badge.
    pub icon: String,
    pub device: String,
    /// The port to switch to, where the device has several.
    pub port: Option<String>,
    pub active: bool,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Listing {
    pub entries: Vec<Entry>,
    /// The default device's mute and level (percent).
    pub muted: bool,
    pub level: u32,
    /// Whether share-audio.sh is on.
    pub sharing: bool,
    /// The tuning filter in front of the default output, if it has one.
    pub tuning: Option<Tuning>,
}

/// One of sound/pipewire's tuning filters (a WirePlumber smart filter):
/// its smart-filter name, PipeWire id, and whether it's on.
#[derive(Debug, Clone, PartialEq)]
pub struct Tuning {
    pub name: String,
    pub id: String,
    pub on: bool,
}

/// A smart filter's target, `{ key = "value" ... }` (PipeWire's relaxed
/// JSON, as pactl shows filter.smart.target), as key/value pairs.
pub fn target_rules(target: &str) -> Vec<(String, String)> {
    static RULE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#""?([\w.\-]+)"?\s*[=:]\s*(?:"([^"]*)"|([^\s,}"]+))"#).unwrap());
    RULE.captures_iter(target).map(|c| {
        let value = c.get(2).or_else(|| c.get(3)).map_or("", |m| m.as_str());
        (c[1].to_string(), value.to_string())
    }).collect()
}

/// The smart filter whose target matches `device` (all its rules hold).
fn tuning_for(devices: &[Value], device: &Value) -> Option<Tuning> {
    let props = &device["properties"];
    devices.iter().map(|d| &d["properties"]).find(|f| {
        f["filter.smart"] == "true" && {
            let rules = target_rules(f["filter.smart.target"].as_str().unwrap_or(""));
            !rules.is_empty() && rules.iter().all(|(k, v)| props[k.as_str()].as_str() == Some(v))
        }
    }).map(|f| Tuning {
        name: f["filter.smart.name"].as_str().unwrap_or("").to_string(),
        id: f["object.id"].as_str().unwrap_or("").to_string(),
        on: true,
    })
}

pub fn tuning_path() -> std::path::PathBuf {
    std::env::var_os("HOME").map_or_else(|| "/".into(), std::path::PathBuf::from).join(".local/state/sound-tuning")
}

/// The tunings turned off in the sound menu: one name a line.
pub fn tunings_off(path: &std::path::Path) -> std::collections::HashSet<String> {
    std::fs::read_to_string(path).unwrap_or_default().lines().map(str::trim)
        .filter(|l| !l.is_empty()).map(String::from).collect()
}

pub fn save_tuning(path: &std::path::Path, name: &str, on: bool) -> std::io::Result<()> {
    let mut off: Vec<String> = tunings_off(path).into_iter().filter(|n| n != name).collect();
    if !on {
        off.push(name.to_string());
    }
    off.sort();
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, off.iter().map(|n| format!("{n}\n")).collect::<String>())
}

/// A device's volume in percent: its loudest channel.
pub fn volume_percent(dev: &Value) -> u32 {
    dev["volume"].as_object().map_or(0, |channels| channels.values()
        .filter_map(|ch| ch["value_percent"].as_str()?.trim_end_matches('%').parse::<u32>().ok())
        .max().unwrap_or(0))
}

/// The icon waybar's volume cell would show for this output and port.
pub fn output_icon(icons: &Value, name: &str, port: &str, form_factor: &str) -> String {
    // A list of icons is the volume steps: the loudest stands for the device.
    let pick = |v: &Value| match v {
        Value::Array(a) => a.last().and_then(Value::as_str).unwrap_or("").to_string(),
        v => v.as_str().unwrap_or("").to_string(),
    };
    if let Some(v) = icons.get(name) {
        return pick(v);
    }
    let key = format!("{port}{form_factor}").to_lowercase();
    PORT_KEYS.iter().find(|k| key.contains(*k) && icons.get(**k).is_some())
        .map_or_else(|| icons.get("default").map_or_else(|| "\u{f057e}".to_string(), pick), |k| pick(&icons[*k]))
}

/// The [source-name]=kind overrides listed in mic.sh.
pub fn mic_kinds(script: &str) -> HashMap<String, String> {
    static LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*\[([^\]]+)\]=(\w+)").unwrap());
    LINE.captures_iter(script).map(|c| (c[1].to_string(), c[2].to_string())).collect()
}

/// What kind of mic a source is, by mic.sh's rules.
pub fn mic_kind(kinds: &HashMap<String, String>, src: &Value, port: &str) -> String {
    static CAMERA: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)webcam|camera").unwrap());
    static HEADSET: LazyLock<Regex> = LazyLock::new(|| Regex::new("headset|headphone").unwrap());
    let name = src["name"].as_str().unwrap_or("");
    let bus = src["properties"]["device.bus"].as_str().unwrap_or("");
    let ff = src["properties"]["device.form_factor"].as_str().unwrap_or("");
    let kind = if let Some(k) = kinds.get(name) {
        return k.clone();
    } else if bus == "bluetooth" || name.starts_with("bluez") {
        "bluetooth"
    } else if matches!(ff, "headset" | "hands-free" | "headphone") {
        "headset"
    } else if ff == "webcam" || CAMERA.is_match(src["description"].as_str().unwrap_or("")) {
        "webcam"
    } else if HEADSET.is_match(port) {
        "headset"
    } else if ff == "internal" || port.contains("internal") {
        "laptop"
    } else if bus == "usb" {
        "usb"
    } else if port == "analog-input-mic" {
        "headset"
    } else {
        "laptop"
    };
    kind.to_string()
}

/// The badge drawn on the mic icon for each kind.
fn mic_badge(kind: &str) -> &'static str {
    match kind {
        "laptop" => "\u{f0322}",
        "headset" => "\u{f02ce}",
        "bluetooth" => BT,
        "webcam" => "\u{f05a0}",
        "usb" => "\u{f0553}",
        "share" => SHARE,
        _ => "",
    }
}

/// The menu's list for `devices` (pactl -f json list sinks|sources) with
/// `default` the default device's name.
pub fn listing(direction: Direction, devices: &Value, default: &str, icons: &Value,
               kinds: &HashMap<String, String>) -> Listing {
    static SUFFIX: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r" (Analog|Digital)? ?(Stereo|Mono|Surround [\d.]+)\b.*$").unwrap());
    let empty = Vec::new();
    let devices = devices.as_array().unwrap_or(&empty);
    let name_of = |d: &Value| d["name"].as_str().unwrap_or("").to_string();
    let default_dev = devices.iter().find(|d| name_of(d) == default);
    let share = if direction == Direction::Out { SHARE_SINK } else { SHARE_MIC };
    let mut entries = Vec::new();
    for dev in devices {
        let name = name_of(dev);
        let props = &dev["properties"];
        // A smart filter (sound/pipewire) sits in front of its device by itself.
        if name.ends_with(".monitor") || props["device.class"] == "monitor" || name == SHARE_SINK || name == SHARE_MIX
            || props["filter.smart"] == "true" {
            continue;
        }
        let all_ports = dev["ports"].as_array().unwrap_or(&empty);
        let ports: Vec<&Value> = all_ports.iter().filter(|p| p["availability"] != "not available").collect();
        let port_label = |port: &str| all_ports.iter().find(|p| p["name"] == port)
            .and_then(|p| p["description"].as_str()).filter(|d| !d.is_empty()).map(String::from);
        let active_port = dev["active_port"].as_str().unwrap_or("");
        let choices: Vec<String> = if ports.len() > 1 {
            ports.iter().map(|p| p["name"].as_str().unwrap_or("").to_string()).collect()
        } else {
            vec![active_port.to_string()]
        };
        let shown = SUFFIX.replace(dev["description"].as_str().unwrap_or(&name), "").into_owned();
        for port in &choices {
            // Built-in sound: the port says more ("Speakers", "Headphones",
            // "Internal Microphone") than the controller's name does.
            let label = match port_label(port) {
                Some(l) if props["device.bus"] == "pci" => l,
                _ => shown.clone(),
            };
            let icon = match direction {
                Direction::Out => {
                    let icon = output_icon(icons, &name, port, props["device.form_factor"].as_str().unwrap_or(""));
                    if name.starts_with("bluez") { icon + BT } else { icon }
                }
                Direction::In => format!("{MIC}<span font_size=\"60%\" rise=\"-4pt\">{}</span>",
                                         mic_badge(&mic_kind(kinds, dev, port))),
            };
            let active = name == default && (choices.len() == 1 || port == active_port);
            entries.push(Entry { label, icon, device: name.clone(),
                                 port: (choices.len() > 1).then(|| port.clone()), active });
        }
    }
    Listing {
        entries,
        muted: default_dev.is_some_and(|d| d["mute"] == true),
        level: default_dev.map_or(0, volume_percent),
        sharing: devices.iter().any(|d| d["name"] == share),
        tuning: default_dev.and_then(|d| tuning_for(devices, d)),
    }
}

/// One stream playing now: whether calls hear it (it plays on share_sink).
#[derive(Debug, Clone, PartialEq)]
pub struct Stream {
    pub index: u64,
    pub label: String,
    pub shared: bool,
}

/// What's playing now (pactl -f json list sink-inputs), minus
/// share-audio.sh's own loopbacks; `short_sinks` is pactl list short sinks.
pub fn streams(short_sinks: &str, inputs: &Value) -> Vec<Stream> {
    let share = short_sinks.lines().map(|l| l.split('\t').collect::<Vec<_>>())
        .find(|f| f.get(1) == Some(&SHARE_SINK)).map(|f| f[0].to_string());
    inputs.as_array().map_or_else(Vec::new, |list| list.iter().filter_map(|st| {
        let props = &st["properties"];
        let node = props["node.name"].as_str().unwrap_or("");
        if node.starts_with("output.loopback") || node.starts_with("input.loopback") {
            return None;
        }
        let app = [props["application.name"].as_str(), props["application.process.binary"].as_str()]
            .into_iter().flatten().find(|s| !s.is_empty()).unwrap_or("App");
        let media = props["media.name"].as_str().unwrap_or("");
        let label = if matches!(media, "" | "Playback" | "playback" | "audio stream") {
            app.to_string()
        } else {
            format!("{app} · {media}")
        };
        Some(Stream { index: st["index"].as_u64()?, label, shared: share.as_deref() == Some(&st["sink"].to_string()) })
    }).collect())
}


// ---- pactl ----

use crate::run;

fn pactl(args: &[&str]) -> String {
    let mut all = vec!["pactl"];
    all.extend_from_slice(args);
    run::output(&all)
}

/// The menu's list for outputs or mics, from pactl. Both pactl calls run at
/// once: each spends ~7 ms connecting.
pub fn load(direction: Direction) -> Listing {
    let kind = if direction == Direction::Out { "sinks" } else { "sources" };
    let devices = std::thread::spawn(move || pactl(&["-f", "json", "list", kind]));
    let default = pactl(&[if direction == Direction::Out { "get-default-sink" } else { "get-default-source" }]);
    let devices: Value = serde_json::from_str(&devices.join().unwrap_or_default()).unwrap_or(Value::Null);
    let config = crate::barconf::runtime();
    let kinds = mic_kinds(&std::fs::read_to_string(crate::paths::repo().join("waybar/scripts/mic.sh")).unwrap_or_default());
    let mut list = listing(direction, &devices, &default, &config["pulseaudio"]["format-icons"], &kinds);
    if let Some(t) = list.tuning.as_mut() {
        t.on = !tunings_off(&tuning_path()).contains(&t.name);
        if !t.on {
            // PipeWire forgets it when it restarts; saying it again is harmless.
            set_filter_disabled(&t.id, true);
        }
    }
    list
}

/// WirePlumber leaves a smart filter out (or puts it back) at once, also
/// for what's playing, when its "filters" metadata says so.
fn set_filter_disabled(id: &str, disabled: bool) {
    run::output(&["pw-metadata", "-n", "filters", id, "filter.smart.disabled", if disabled { "true" } else { "false" }]);
}

/// Turns a tuning filter on or off, now and at later logins.
pub fn set_tuning(tuning: &Tuning, on: bool) {
    let _ = save_tuning(&tuning_path(), &tuning.name, on);
    set_filter_disabled(&tuning.id, !on);
}

/// Turns off again the tunings saved as off (at login: PipeWire forgets).
pub fn restore_tunings() {
    let off = tunings_off(&tuning_path());
    if off.is_empty() {
        return;
    }
    let devices: Value = serde_json::from_str(&pactl(&["-f", "json", "list", "sinks"])).unwrap_or(Value::Null);
    for p in devices.as_array().into_iter().flatten().map(|d| &d["properties"]) {
        if p["filter.smart"] == "true" && p["filter.smart.name"].as_str().is_some_and(|n| off.contains(n)) {
            set_filter_disabled(p["object.id"].as_str().unwrap_or(""), true);
        }
    }
}

/// What's playing now, and whether calls hear each.
pub fn load_streams() -> Vec<Stream> {
    let sinks = std::thread::spawn(|| pactl(&["list", "short", "sinks"]));
    let inputs: Value = serde_json::from_str(&pactl(&["-f", "json", "list", "sink-inputs"])).unwrap_or(Value::Null);
    streams(&sinks.join().unwrap_or_default(), &inputs)
}

/// Sets the default device's volume, without waiting.
pub fn set_volume(direction: Direction, percent: u32) {
    run::background(&["pactl", &format!("set-{}-volume", direction.kind()), direction.default_target(), &format!("{percent}%")]);
}

/// Mutes or unmutes the default device, without waiting.
pub fn set_mute(direction: Direction, muted: bool) {
    run::background(&["pactl", &format!("set-{}-mute", direction.kind()), direction.default_target(),
                      if muted { "1" } else { "0" }]);
}

/// Turns share-audio.sh on or off (waits: it loads ~8 modules).
pub fn set_sharing(on: bool) {
    let script = crate::paths::repo().join("waybar/scripts/share-audio.sh");
    let _ = std::process::Command::new(script).arg(if on { "on" } else { "off" })
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
}

/// Plays a stream where calls hear it (share_sink) or back on the default output.
pub fn share_stream(index: u64, on: bool) {
    run::background(&["pactl", "move-sink-input", &index.to_string(), if on { SHARE_SINK } else { "@DEFAULT_SINK@" }]);
}

/// Makes a device (and port) the default; WirePlumber moves whatever is
/// playing or recording over to it. Another mic while sharing stops
/// sharing first (it restores the mic it replaced, then this picks the
/// one asked for).
pub fn select(direction: Direction, device: &str, port: Option<&str>) {
    if direction == Direction::In && device != SHARE_MIC && pactl(&["list", "short", "sources"]).contains(SHARE_MIC) {
        set_sharing(false);
    }
    let kind = direction.kind();
    if let Some(port) = port {
        pactl(&[&format!("set-{kind}-port"), device, port]);
    }
    pactl(&[&format!("set-default-{kind}"), device]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> String {
        std::fs::read_to_string(format!("{}/tests/fixtures/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    fn repo_file(path: &str) -> String {
        std::fs::read_to_string(format!("{}/../{path}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// The listing desk menu --list prints.
    fn as_list(d: Direction, l: &Listing) -> Vec<String> {
        let mut out = vec![
            format!("{} level {}%", d.name(), l.level),
            format!("{} {}", d.name(), if l.sharing { "sharing" } else { "not sharing" }),
            format!("{} {}", d.name(), if l.muted { "muted" } else { "not muted" }),
        ];
        for e in &l.entries {
            out.push(format!("{} {} {} {} | {} {}", d.name(), if e.active { "*" } else { " " }, e.icon, e.label,
                             e.device, e.port.as_deref().unwrap_or("")));
        }
        out
    }

    #[test]
    fn lists_what_the_python_menu_listed() {
        let config = crate::barconf::load(&std::path::PathBuf::from(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../waybar/config.jsonc")));
        let icons = &config["pulseaudio"]["format-icons"];
        let kinds = mic_kinds(&repo_file("waybar/scripts/mic.sh"));
        let sinks: Value = serde_json::from_str(&fixture("sinks.json")).unwrap();
        let sources: Value = serde_json::from_str(&fixture("sources.json")).unwrap();
        let mut got = as_list(Direction::Out, &listing(Direction::Out, &sinks,
            "alsa_output.pci-0000_00_1f.3.analog-stereo", icons, &kinds));
        got.extend(as_list(Direction::In, &listing(Direction::In, &sources,
            "alsa_input.pci-0000_00_1f.3.analog-stereo", icons, &kinds)));
        let want: Vec<String> = fixture("list-python.txt").lines().skip(1).map(String::from).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn lists_the_streams_the_python_menu_listed() {
        let inputs: Value = serde_json::from_str(&fixture("sink-inputs.json")).unwrap();
        let got: Vec<String> = streams("51\tbuilt-in\n54\tshare_sink\n", &inputs).iter()
            .map(|s| format!("{} | {} | {}", s.index, s.label, if s.shared { "True" } else { "False" })).collect();
        let want: Vec<String> = fixture("streams-python.txt").lines().map(String::from).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn leaves_out_smart_filters() {
        // sound/pipewire's tuning filters sit in front of a device by
        // themselves: picking one in the menu would only bypass the device.
        let sinks = serde_json::json!([
            {"name": "alsa_output.speakers", "description": "Speakers", "properties": {}, "ports": []},
            {"name": "effect_input.speakers", "description": "Speaker tuning",
             "properties": {"filter.smart": "true"}, "ports": []},
            {"name": "effect_input.headphones-3d", "description": "Headphones 3D (Atmos)",
             "properties": {"media.class": "Audio/Sink"}, "ports": []}]);
        let got: Vec<String> = listing(Direction::Out, &sinks, "alsa_output.speakers", &Value::Null, &HashMap::new())
            .entries.into_iter().map(|e| e.device).collect();
        assert_eq!(got, ["alsa_output.speakers", "effect_input.headphones-3d"]);
    }

    #[test]
    fn headphones_3d_has_its_own_icon() {
        let config = crate::barconf::load(&std::path::PathBuf::from(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../waybar/config.jsonc")));
        let icons = &config["pulseaudio"]["format-icons"];
        let icon = output_icon(icons, "effect_input.headphones-3d", "", "headphone");
        assert_eq!(icon, "\u{f0ec7}"); // md-rotate_3d: a "3D" in turning arrows
        assert_ne!(icon, output_icon(icons, "alsa_output.usb-other", "", "headphone"));
        assert_eq!(icons["effect_input.headphones-3d-muted"], "\u{f0ec7}");
    }

    #[test]
    fn reads_a_filters_target() {
        let pair = |k: &str, v: &str| (k.to_string(), v.to_string());
        assert_eq!(target_rules(r#"{ alsa.components = "USB31b2:0111" media.class = "Audio/Sink" }"#),
                   [pair("alsa.components", "USB31b2:0111"), pair("media.class", "Audio/Sink")]);
        assert_eq!(target_rules(r#"{ "node.name": "x,y" }"#), [pair("node.name", "x,y")]);
        assert_eq!(target_rules("{ node.name = plain }"), [pair("node.name", "plain")]);
        assert!(target_rules("").is_empty());
    }

    #[test]
    fn finds_the_tuning_in_front_of_the_default_output() {
        let speakers = "HDA:10ec0257,17aa3dfa,00100001";
        let sinks = serde_json::json!([
            {"name": "alsa_output.speakers", "description": "Speakers", "ports": [],
             "properties": {"alsa.components": speakers, "media.class": "Audio/Sink"}},
            {"name": "alsa_output.usb-ew300", "description": "EW300", "ports": [],
             "properties": {"alsa.components": "USB31b2:0111", "media.class": "Audio/Sink"}},
            {"name": "alsa_output.hdmi", "description": "HDMI", "ports": [], "properties": {"media.class": "Audio/Sink"}},
            {"name": "effect_input.speakers", "properties": {"filter.smart": "true", "filter.smart.name": "speakers",
             "object.id": "43", "filter.smart.target": format!("{{ alsa.components = \"{speakers}\" }}")}},
            {"name": "effect_input.ew300", "properties": {"filter.smart": "true", "filter.smart.name": "ew300",
             "object.id": "45", "filter.smart.target": "{ alsa.components = \"USB31b2:0111\" media.class = \"Audio/Sink\" }"}},
            {"name": "effect_input.headphones-3d", "description": "Headphones 3D (Atmos)", "ports": [],
             "properties": {"object.id": "47"}}]);
        let at = |default: &str| listing(Direction::Out, &sinks, default, &Value::Null, &HashMap::new()).tuning;
        assert_eq!(at("alsa_output.speakers"), Some(Tuning { name: "speakers".into(), id: "43".into(), on: true }));
        assert_eq!(at("alsa_output.usb-ew300").map(|t| t.name), Some("ew300".into()));
        assert_eq!(at("alsa_output.hdmi"), None);
        assert_eq!(at("effect_input.headphones-3d"), None);
    }

    #[test]
    fn remembers_which_tunings_are_off() {
        let dir = std::env::temp_dir().join(format!("desk-tuning-{}", std::process::id()));
        let path = dir.join("state/sound-tuning");
        assert!(tunings_off(&path).is_empty());
        save_tuning(&path, "speakers", false).unwrap();
        save_tuning(&path, "ew300", false).unwrap();
        save_tuning(&path, "ew300", false).unwrap();
        save_tuning(&path, "speakers", true).unwrap();
        assert_eq!(tunings_off(&path), std::collections::HashSet::from(["ew300".to_string()]));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "ew300\n");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn reads_the_loudest_channel() {
        let dev = serde_json::json!({"volume": {"l": {"value_percent": "40%"}, "r": {"value_percent": "45%"}}});
        assert_eq!(volume_percent(&dev), 45);
        assert_eq!(volume_percent(&serde_json::json!({})), 0);
    }
}
