//! Display settings: what the window (desk-ui displays) and the watcher
//! (`desk displays --watch`) share. The screens as sway reports them, the
//! sway commands that set them, where a dragged screen lands, the settings
//! remembered per screen, Duplicate (wl-mirror) and the tablet screen's
//! settings (tablet.sh).
//!
//! Settings are remembered per screen (make, model and serial, so another
//! monitor on the same HDMI port gets its own) in ~/.local/state/displays.json,
//! and written as sway output lines to ~/.config/sway/outputs, which the sway
//! config includes. Which screens are off is applied by the watcher, not
//! sway: "Show only on the external screen" turns the laptop panel off only
//! while that screen is plugged in, and the panel comes back on when it's
//! unplugged, so you're never left with every screen off.

use crate::{paths, sway};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

pub const APP_ID: &str = "dotfiles.Displays";
pub const KEEP_SECONDS: u32 = 7;
pub const SCALES: [f64; 7] = [1.0, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0];
pub const ORIENTATIONS: [(&str, &str); 4] =
    [("normal", "Landscape"), ("90", "Portrait"), ("180", "Landscape (flipped)"), ("270", "Portrait (flipped)")];
const SIDEWAYS: [&str; 4] = ["90", "270", "flipped-90", "flipped-270"];
/// Tablet quality: the same 1600×1068 layout at more pixels (Xiaomi Pad 8: 3200×2136).
pub const QUALITIES: [(&str, f64, &str); 3] = [
    ("1600x1068", 1.0, "Fast · 1600 × 1068"),
    ("2400x1602", 1.5, "Balanced · 2400 × 1602"),
    ("3200x2136", 2.0, "Sharp · 3200 × 2136"),
];

/// The tablet's virtual screen's label.
pub const TABLET: &str = "Tablet";

/// Width, height (px) and refresh rate (mHz; 0: automatic).
pub type Mode = (i64, i64, i64);

/// A connected screen, as the window edits it.
#[derive(Debug, Clone, PartialEq)]
pub struct Screen {
    /// What its settings are kept under: make, model and serial (its port
    /// name when two screens share those).
    pub id: String,
    /// Its port (eDP-1, HDMI-A-1, ...).
    pub name: String,
    pub active: bool,
    pub internal: bool,
    /// What it can do, biggest first.
    pub modes: Vec<Mode>,
    pub label: String,
    /// Adaptive sync and HDR, None when it has neither.
    pub vrr: Option<bool>,
    pub hdr: Option<bool>,
    pub mode: Mode,
    pub scale: f64,
    pub transform: String,
    pub x: i64,
    pub y: i64,
    /// Its number in the window (1: the laptop's panel).
    pub number: usize,
}

// ── files ─────────────────────────────────────────────────────────────────

fn home() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from)
}

pub fn state_path() -> PathBuf {
    home().join(".local/state/displays.json")
}

pub fn outputs_path() -> PathBuf {
    home().join(".config/sway/outputs")
}

/// tablet.sh's keys, password and quality.
pub fn wayvnc_dir() -> PathBuf {
    home().join(".config/wayvnc")
}

pub fn tablet_script() -> PathBuf {
    paths::repo().join("sway/scripts/tablet.sh")
}

/// The saved state: {"outputs": {id: settings}, "disabled": [id], "duplicate": bool}.
pub fn load_state(path: &Path) -> Value {
    let mut state = std::fs::read_to_string(path).ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .filter(Value::is_object).unwrap_or_else(|| json!({}));
    if !state["outputs"].is_object() {
        state["outputs"] = json!({});
    }
    if !state["disabled"].is_array() {
        state["disabled"] = json!([]);
    }
    state
}

// ── the screens ───────────────────────────────────────────────────────────

pub fn is_internal(name: &str) -> bool {
    ["eDP", "LVDS", "DSI"].iter().any(|p| name.starts_with(p))
}

fn ident(o: &Value) -> String {
    let s = |k: &str| o[k].as_str().unwrap_or("").to_string();
    format!("{} {} {}", s("make"), s("model"), s("serial"))
}

fn mode_of(v: &Value) -> Option<Mode> {
    match v {
        Value::Array(a) if a.len() == 3 => Some((a[0].as_i64()?, a[1].as_i64()?, a[2].as_i64()?)),
        Value::Object(_) => Some((v["width"].as_i64()?, v["height"].as_i64()?, v["refresh"].as_i64()?)),
        _ => None,
    }
}

/// The connected screens (sway's get_outputs), laptop panel first. A screen
/// that's off gets what it had last time (`state`), else its best mode at
/// 100%. `tablet`: the tablet's virtual screen (tablet.sh), if it's on.
pub fn entries_from(outputs: &Value, state: &Value, tablet: Option<&str>) -> Vec<Screen> {
    let saved = &state["outputs"];
    let mut raw: Vec<&Value> = outputs.as_array().into_iter().flatten()
        .filter(|o| !o["non_desktop"].as_bool().unwrap_or(false)).collect();
    raw.sort_by_key(|o| {
        let name = o["name"].as_str().unwrap_or("");
        (!is_internal(name), name.to_string())
    });
    // Two of the same monitor without serial numbers can't be told apart by
    // make/model/serial: those go by their port name instead.
    let idents: Vec<String> = raw.iter().map(|o| ident(o)).collect();
    let mut screens = Vec::new();
    for (o, id) in raw.iter().zip(&idents) {
        let name = o["name"].as_str().unwrap_or("").to_string();
        let key = if idents.iter().filter(|i| *i == id).count() == 1 { id.clone() } else { name.clone() };
        let mut modes: Vec<Mode> = o["modes"].as_array().into_iter().flatten().filter_map(mode_of)
            .collect::<BTreeSet<_>>().into_iter().collect();
        modes.sort_by_key(|m| std::cmp::Reverse((m.0 * m.1, m.2)));
        let keep = &saved[&key];
        let has = |f: &str| o["features"][f].as_bool().unwrap_or(false);
        let internal = is_internal(&name);
        let label = if internal {
            "Built-in display".to_string()
        } else if Some(name.as_str()) == tablet {
            TABLET.to_string()
        } else {
            let parts: Vec<&str> = ["make", "model"].iter().filter_map(|k| o[*k].as_str())
                .filter(|p| !p.is_empty() && *p != "Unknown").collect();
            if parts.is_empty() { name.clone() } else { parts.join(" ") }
        };
        let active = o["active"].as_bool().unwrap_or(false);
        let current = o.get("current_mode").filter(|c| c.as_object().is_some_and(|m| !m.is_empty()));
        let mut e = Screen {
            id: key.clone(), name: name.clone(), active, internal, modes: modes.clone(), label,
            vrr: None, hdr: None, mode: (1920, 1080, 60000), scale: 1.0, transform: "normal".into(),
            x: 0, y: 0, number: 0,
        };
        match current.and_then(mode_of).filter(|_| active) {
            Some(mode) => {
                e.mode = mode;
                e.scale = o["scale"].as_f64().unwrap_or(1.0);
                e.transform = o["transform"].as_str().unwrap_or("normal").to_string();
                e.x = o["rect"]["x"].as_i64().unwrap_or(0);
                e.y = o["rect"]["y"].as_i64().unwrap_or(0);
                if has("adaptive_sync") {
                    e.vrr = Some(o["adaptive_sync_status"].as_str() == Some("enabled"));
                }
                if has("hdr") {
                    e.hdr = Some(truthy(&o["hdr"]));
                }
            }
            None => {
                e.mode = mode_of(&keep["mode"]).or(modes.first().copied()).unwrap_or((1920, 1080, 60000));
                e.scale = keep["scale"].as_f64().unwrap_or(1.0);
                e.transform = keep["transform"].as_str().unwrap_or("normal").to_string();
                e.x = keep["x"].as_i64().unwrap_or(0);
                e.y = keep["y"].as_i64().unwrap_or(0);
                // (kept as null: none, as it was saved)
                let kept = |k: &str| keep.get(k).map_or(Some(false), Value::as_bool);
                if has("adaptive_sync") {
                    e.vrr = kept("vrr");
                }
                if has("hdr") {
                    e.hdr = kept("hdr");
                }
            }
        }
        screens.push(e);
    }
    for (n, e) in screens.iter_mut().enumerate() {
        e.number = n + 1;
    }
    screens
}

fn truthy(v: &Value) -> bool {
    match v {
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
        Value::Null => false,
    }
}

/// The tablet's virtual screen (tablet.sh) while it's set up.
fn tablet_name() -> Option<String> {
    std::fs::read_to_string(paths::runtime().join("tablet-output")).ok()
        .map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}

/// The connected screens now.
pub fn entries() -> Vec<Screen> {
    entries_from(&sway::outputs(), &load_state(&state_path()), tablet_name().as_deref())
}

/// Logical size: what the layout (and the arrangement view) uses.
pub fn size(e: &Screen) -> (i64, i64) {
    let (mut w, mut h) = (e.mode.0, e.mode.1);
    if SIDEWAYS.contains(&e.transform.as_str()) {
        std::mem::swap(&mut w, &mut h);
    }
    ((w as f64 / e.scale) as i64, (h as f64 / e.scale) as i64)
}

/// A number as Python's "{:g}" writes it: 6 significant digits, no
/// trailing zeros (1.5, 1, 1.33333).
pub fn fmt_g(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let exp = v.abs().log10().floor() as i32;
    let decimals = (5 - exp).max(0) as usize;
    let s = format!("{v:.decimals$}");
    if s.contains('.') { s.trim_end_matches('0').trim_end_matches('.').to_string() } else { s }
}

/// The sway command that sets a screen up.
pub fn command(e: &Screen) -> String {
    if !e.active {
        return format!("output \"{}\" disable", e.id);
    }
    let (w, h, r) = e.mode;
    let at = if r != 0 { format!("@{:.3}Hz", r as f64 / 1000.0) } else { String::new() };
    let mut cmd = format!("output \"{}\" enable mode {w}x{h}{at} pos {} {} scale {} transform {}",
                          e.id, e.x, e.y, fmt_g(e.scale), e.transform);
    if let Some(vrr) = e.vrr {
        cmd += if vrr { " adaptive_sync on" } else { " adaptive_sync off" };
    }
    if let Some(hdr) = e.hdr {
        cmd += if hdr { " hdr on" } else { " hdr off" };
    }
    cmd
}

/// The commands for all the screens: those on first, so there's always one
/// showing.
pub fn apply_commands(screens: &[Screen]) -> Vec<String> {
    let mut on: Vec<String> = screens.iter().filter(|e| e.active).map(command).collect();
    on.extend(screens.iter().filter(|e| !e.active).map(command));
    on
}

/// Sets the screens up: sway's errors.
pub fn apply(screens: &[Screen]) -> Vec<String> {
    sway::run(&apply_commands(screens))
}

/// `state` with the screens' settings remembered (and Duplicate, when
/// given), and the sway output lines for ~/.config/sway/outputs.
pub fn saved(screens: &[Screen], duplicate: Option<bool>, mut state: Value) -> (Value, String) {
    if let Some(d) = duplicate {
        state["duplicate"] = json!(d);
    }
    for e in screens {
        state["outputs"][&e.id] = json!({"mode": [e.mode.0, e.mode.1, e.mode.2], "scale": e.scale,
            "transform": e.transform, "x": e.x, "y": e.y, "vrr": e.vrr, "hdr": e.hdr});
        if e.label == TABLET {
            state["outputs"][&e.id]["tablet"] = json!(true);
        }
    }
    let connected: BTreeSet<&str> = screens.iter().map(|e| e.id.as_str()).collect();
    let mut disabled: BTreeSet<String> = state["disabled"].as_array().into_iter().flatten()
        .filter_map(|v| v.as_str()).filter(|id| !connected.contains(id)).map(String::from).collect();
    disabled.extend(screens.iter().filter(|e| !e.active).map(|e| e.id.clone()));
    state["disabled"] = json!(disabled);

    let mut lines = vec![
        "# Written by desk-ui displays (rust/src/bin/desk-ui/displays.rs), the display".to_string(),
        "# settings window ($mod+Shift+p). Changes made here are replaced the next time".into(),
        "# you change a setting there. Which screens are off isn't kept here:".into(),
        "# desk displays --watch applies that as screens are plugged in.".into(),
        String::new(),
    ];
    let outputs: BTreeMap<String, Value> = state["outputs"].as_object().map(|m| m.clone().into_iter().collect())
        .unwrap_or_default();
    for (key, s) in &outputs {
        let e = Screen {
            id: key.clone(), name: String::new(), active: true, internal: false, modes: Vec::new(),
            label: String::new(), vrr: s["vrr"].as_bool(), hdr: s["hdr"].as_bool(),
            mode: mode_of(&s["mode"]).unwrap_or((1920, 1080, 60000)), scale: s["scale"].as_f64().unwrap_or(1.0),
            transform: s["transform"].as_str().unwrap_or("normal").into(),
            x: s["x"].as_i64().unwrap_or(0), y: s["y"].as_i64().unwrap_or(0), number: 0,
        };
        // The tablet: only where it goes. Its size and scale are the tablet
        // settings' (tablet.sh), which a size here would undo at a reload.
        if s["tablet"].as_bool() == Some(true) {
            lines.push(format!("output \"{key}\" pos {} {} transform {}", e.x, e.y, e.transform));
        } else {
            lines.push(command(&e).replacen(" enable", "", 1));
        }
    }
    (state, lines.join("\n") + "\n")
}

/// Remembers the screens' settings (and Duplicate, when given).
pub fn save(screens: &[Screen], duplicate: Option<bool>) {
    let (state, outputs) = saved(screens, duplicate, load_state(&state_path()));
    let _ = write(&state_path(), &(serde_json::to_string_pretty(&state).unwrap_or_default() + "\n"));
    let _ = write(&outputs_path(), &outputs);
}

fn write(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, text)
}

// ── arranging ─────────────────────────────────────────────────────────────

/// A rectangle: x, y, width, height.
pub type Rect = (i64, i64, i64, i64);

pub fn overlaps(a: Rect, b: Rect) -> bool {
    a.0 < b.0 + b.2 && b.0 < a.0 + a.2 && a.1 < b.1 + b.3 && b.1 < a.1 + a.3
}

/// Where to put a w×h screen dropped at x, y: the nearest spot touching
/// another screen along an edge, without covering any of them. Top, bottom
/// and centre lines pull it into line when they're close.
pub fn snap(x: i64, y: i64, w: i64, h: i64, others: &[Rect]) -> (i64, i64) {
    if others.is_empty() {
        return (0, 0);
    }
    let pull = 0.08 * w.max(h) as f64;
    let near = |a: i64, lines: [i64; 3]| lines.into_iter().find(|l| ((a - l).abs() as f64) < pull).unwrap_or(a);
    let mut candidates = Vec::new();
    for &(ox, oy, ow, oh) in others {
        for cx in [ox - w, ox + ow] {
            // left or right of it, sharing at least this much edge, not just a corner
            let edge = 64.min(h).min(oh);
            let cy = y.max(oy - h + edge).min(oy + oh - edge);
            candidates.push((cx, near(cy, [oy, oy + oh - h, oy + (oh - h).div_euclid(2)])));
        }
        for cy in [oy - h, oy + oh] {
            // above or below it
            let edge = 64.min(w).min(ow);
            let cx = x.max(ox - w + edge).min(ox + ow - edge);
            candidates.push((near(cx, [ox, ox + ow - w, ox + (ow - w).div_euclid(2)]), cy));
        }
    }
    let free = candidates.into_iter().filter(|c| !others.iter().any(|o| overlaps((c.0, c.1, w, h), *o)));
    free.min_by_key(|c| (c.0 - x).pow(2) + (c.1 - y).pow(2)).unwrap_or_else(|| {
        (others.iter().map(|o| o.0 + o.2).max().unwrap_or(0), others.iter().map(|o| o.1).min().unwrap_or(0))
    })
}

/// Re-snaps the moved screen (or any that now overlap after a size change,
/// or that touch none of the others) and shifts everything so the layout
/// starts at 0,0.
pub fn tidy(screens: &mut [Screen], moved: Option<usize>) {
    let on: Vec<usize> = (0..screens.len()).filter(|&i| screens[i].active).collect();
    for &i in &on {
        let others: Vec<Rect> = on.iter().filter(|&&j| j != i).map(|&j| {
            let (w, h) = size(&screens[j]);
            (screens[j].x, screens[j].y, w, h)
        }).collect();
        let (w, h) = size(&screens[i]);
        let rect = (screens[i].x, screens[i].y, w, h);
        let touching = others.iter().any(|o| overlaps((rect.0 - 1, rect.1 - 1, rect.2 + 2, rect.3 + 2), *o));
        if moved == Some(i) || others.iter().any(|o| overlaps(rect, *o)) || (!others.is_empty() && !touching) {
            (screens[i].x, screens[i].y) = snap(rect.0, rect.1, w, h, &others);
        }
    }
    if let (Some(dx), Some(dy)) = (on.iter().map(|&i| screens[i].x).min(), on.iter().map(|&i| screens[i].y).min()) {
        for &i in &on {
            screens[i].x -= dx;
            screens[i].y -= dy;
        }
    }
}

/// Puts a screen that's coming back on to the right of those on.
fn beside_others(screens: &mut [Screen], i: usize) {
    let others: Vec<(i64, i64)> = screens.iter().enumerate().filter(|(j, o)| o.active && *j != i)
        .map(|(_, o)| (o.x + size(o).0, o.y)).collect();
    if !others.is_empty() {
        screens[i].x = others.iter().map(|o| o.0).max().unwrap();
        screens[i].y = others.iter().map(|o| o.1).min().unwrap();
    }
}

/// A setting the window changes on one screen.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    Active(bool),
    Mode(Mode),
    Scale(f64),
    Transform(String),
    Vrr(bool),
    Hdr(bool),
}

/// Changes one screen's setting, then tidies the layout.
pub fn set(screens: &mut [Screen], id: &str, change: Change) {
    let Some(i) = screens.iter().position(|e| e.id == id) else { return };
    let active = matches!(change, Change::Active(_));
    match change {
        Change::Active(on) => {
            screens[i].active = on;
            if on {
                beside_others(screens, i);
            }
        }
        Change::Mode(m) => screens[i].mode = m,
        Change::Scale(s) => screens[i].scale = s,
        Change::Transform(t) => screens[i].transform = t,
        Change::Vrr(v) => screens[i].vrr = Some(v),
        Change::Hdr(v) => screens[i].hdr = Some(v),
    }
    tidy(screens, active.then_some(i));
}

/// A new size for a screen: its refresh rate kept if that size has it, else
/// the fastest.
pub fn with_size(e: &Screen, wh: (i64, i64)) -> Mode {
    let rates: Vec<i64> = e.modes.iter().filter(|m| (m.0, m.1) == wh).map(|m| m.2).collect();
    let r = if rates.contains(&e.mode.2) { e.mode.2 } else { rates.iter().copied().max().unwrap_or(60000) };
    (wh.0, wh.1, r)
}

/// "Multiple displays", choice `index`: 0 extends across every screen, 1
/// duplicates screen 1 on the others, 2 on shows only on one. Duplicate's
/// new value, and the screen to pick (for "show only").
pub fn multi(screens: &mut [Screen], index: usize) -> (bool, Option<String>) {
    let only = if index >= 2 { index - 1 } else { 0 }; // screen number, 0 for all
    for n in 1..=screens.len() {
        let was = screens[n - 1].active;
        screens[n - 1].active = only == 0 || n == only;
        if screens[n - 1].active && !was {
            beside_others(screens, n - 1);
        }
    }
    let selected = (only > 0).then(|| screens[only - 1].id.clone());
    tidy(screens, None);
    (index == 1, selected)
}

// ── what the window shows ─────────────────────────────────────────────────

/// A refresh rate's label: "60 Hz", "59.95 Hz", "Automatic".
pub fn rate(r: i64) -> String {
    if r == 0 {
        return "Automatic".into();
    }
    let s = format!("{:.2}", r as f64 / 1000.0);
    format!("{} Hz", s.trim_end_matches('0').trim_end_matches('.'))
}

/// The "Multiple displays" choices, and which is chosen now.
pub fn multi_options(screens: &[Screen], duplicate: bool) -> (Vec<String>, usize) {
    let first = &screens[0];
    let mut options = vec!["Extend these displays".to_string(), format!("Duplicate {}: {}", first.number, first.label)];
    options.extend(screens.iter().map(|e| format!("Show only on {}: {}", e.number, e.label)));
    let on: Vec<usize> = (0..screens.len()).filter(|&i| screens[i].active).collect();
    let pick = match on.as_slice() {
        [_, _, ..] => usize::from(duplicate),
        [i] => 2 + i,
        [] => 0,
    };
    (options, pick)
}

/// What Duplicate shows, while it's on.
pub fn mirror_hint(screens: &[Screen]) -> String {
    let on: Vec<&Screen> = screens.iter().filter(|e| e.active).collect();
    let many = on.len() > 2;
    let rest: Vec<String> = on[1..].iter().map(|e| e.number.to_string()).collect();
    format!("Screen{} {} show{} a copy of screen {} ({}), scaled to fit, with black bars if the shapes differ.",
            if many { "s" } else { "" }, rest.join(", "), if many { "" } else { "s" }, on[0].number, on[0].label)
}

/// The resolutions to offer: each size once, biggest first (the current one
/// first if the screen doesn't list it), and their labels.
pub fn sizes(e: &Screen) -> (Vec<(i64, i64)>, Vec<String>) {
    let mut sizes: Vec<(i64, i64)> = Vec::new();
    for m in &e.modes {
        if !sizes.contains(&(m.0, m.1)) {
            sizes.push((m.0, m.1));
        }
    }
    if !sizes.contains(&(e.mode.0, e.mode.1)) {
        sizes.insert(0, (e.mode.0, e.mode.1));
    }
    let labels = sizes.iter().enumerate()
        .map(|(i, (w, h))| format!("{w} × {h}{}", if i == 0 { "  (Recommended)" } else { "" })).collect();
    (sizes, labels)
}

/// The refresh rates of the current size, fastest first.
pub fn rates(e: &Screen) -> Vec<i64> {
    let mut rates: BTreeSet<i64> = e.modes.iter().filter(|m| (m.0, m.1) == (e.mode.0, e.mode.1)).map(|m| m.2).collect();
    rates.insert(e.mode.2);
    rates.into_iter().rev().collect()
}

/// The scales to offer (the current one too) and their labels ("150%").
pub fn scales(e: &Screen) -> (Vec<f64>, Vec<String>) {
    let mut scales: Vec<f64> = SCALES.to_vec();
    if !scales.contains(&e.scale) {
        scales.push(e.scale);
        scales.sort_by(f64::total_cmp);
    }
    let labels = scales.iter().map(|s| format!("{}%", fmt_g(s * 100.0))).collect();
    (scales, labels)
}

/// The orientations to offer (the current one too, if it's a flipped one).
pub fn orientations(e: &Screen) -> Vec<(String, String)> {
    let mut turns: Vec<(String, String)> = ORIENTATIONS.iter().map(|(t, l)| (t.to_string(), l.to_string())).collect();
    if !turns.iter().any(|(t, _)| *t == e.transform) {
        let label = e.transform.replace('-', " ");
        let mut c = label.chars();
        let label = c.next().map_or(String::new(), |f| f.to_uppercase().chain(c.flat_map(char::to_lowercase)).collect());
        turns.push((e.transform.clone(), label));
    }
    turns
}

/// The arrangement view's scale and offset: px = ox + x * k.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub k: f64,
    pub ox: f64,
    pub oy: f64,
}

/// A screen's box in the arrangement: the screen's index, and its rect in
/// layout pixels.
pub type Bx = (usize, i64, i64, i64, i64);

/// The screens' boxes in the arrangement view (those off greyed to the
/// right of the rest), and the view that fits them in `width`×`height`
/// (`view`, if given, is kept: it's frozen while dragging).
pub fn layout(screens: &[Screen], width: f64, height: f64, view: Option<View>) -> (Vec<Bx>, View) {
    let mut boxes: Vec<Bx> = Vec::new();
    for (i, e) in screens.iter().enumerate().filter(|(_, e)| e.active) {
        let (w, h) = size(e);
        boxes.push((i, e.x, e.y, w, h));
    }
    let mut x = boxes.iter().map(|b| b.1 + b.3).max().unwrap_or(0) + 200;
    for (i, e) in screens.iter().enumerate().filter(|(_, e)| !e.active) {
        let (w, h) = size(e);
        boxes.push((i, x, 0, w, h));
        x += w + 200;
    }
    let view = view.unwrap_or_else(|| {
        let x0 = boxes.iter().map(|b| b.1).min().unwrap_or(0) as f64;
        let y0 = boxes.iter().map(|b| b.2).min().unwrap_or(0) as f64;
        let x1 = boxes.iter().map(|b| b.1 + b.3).max().unwrap_or(0) as f64;
        let y1 = boxes.iter().map(|b| b.2 + b.4).max().unwrap_or(0) as f64;
        let pad = 28.0;
        let k = ((width - 2.0 * pad) / (x1 - x0).max(1.0)).min((height - 2.0 * pad) / (y1 - y0).max(1.0));
        View { k, ox: (width - (x1 - x0) * k) / 2.0 - x0 * k, oy: (height - (y1 - y0) * k) / 2.0 - y0 * k }
    });
    (boxes, view)
}

/// The screen (index) under a point of the view, the topmost first.
pub fn hit(boxes: &[Bx], view: View, px: f64, py: f64) -> Option<usize> {
    let View { k, ox, oy } = view;
    boxes.iter().rev().find(|&&(_, x, y, w, h)| {
        ox + x as f64 * k <= px && px <= ox + (x + w) as f64 * k && oy + y as f64 * k <= py && py <= oy + (y + h) as f64 * k
    }).map(|b| b.0)
}

// ── the watcher's part ────────────────────────────────────────────────────

/// Turns screens on or off as last chosen (`disabled`), but never all of
/// them: the commands, those turning a screen on first.
pub fn enforce_commands(screens: &mut [Screen], disabled: &[String]) -> Vec<String> {
    let mut want_on: Vec<bool> = screens.iter().map(|e| !disabled.contains(&e.id)).collect();
    if !want_on.contains(&true) && !screens.is_empty() {
        let pick = screens.iter().position(|e| e.internal).unwrap_or(0);
        want_on[pick] = true;
    }
    let mut commands = Vec::new();
    for (e, on) in screens.iter_mut().zip(want_on) {
        if on != e.active {
            e.active = on;
            commands.push(command(e));
        }
    }
    commands.sort_by_key(|c| c.ends_with(" disable"));
    commands
}

/// The notification's text for a screen that's just been plugged in.
pub fn offer_text(e: &Screen) -> String {
    let (w, h, r) = e.mode;
    if e.active {
        format!("{} ({}), {w}×{h} at {} Hz", e.label, e.name, (r as f64 / 1000.0).round_ties_even())
    } else {
        format!("{} ({}) is off", e.label, e.name)
    }
}

/// Asks whether to open the window for a newly connected screen (a
/// notification with a button); opens it if so.
fn offer(e: &Screen) {
    let out = std::process::Command::new("notify-send")
        .args(["-a", "Displays", "-i", "video-display", "-A", "open=Display settings", "Display connected", &offer_text(e)])
        .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output();
    if out.is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "open") {
        crate::run::detached(&[&paths::sibling("desk-ui").to_string_lossy(), "displays"]);
    }
}

/// Turns screens on or off as last chosen, but never all of them.
fn enforce(screens: &mut [Screen]) {
    let disabled: Vec<String> = load_state(&state_path())["disabled"].as_array().into_iter().flatten()
        .filter_map(|v| v.as_str().map(String::from)).collect();
    sway::run(&enforce_commands(screens, &disabled));
}

/// `desk displays --watch`, started by sway: applies "Show only on ..." as
/// screens come and go, keeps Duplicate's copies running, and offers the
/// window when a new screen is connected. One copy runs.
pub fn watch() -> i32 {
    let Ok(lock) = std::fs::File::create(paths::runtime().join("displays-watch.lock")) else { return 1 };
    // SAFETY: flock on a file held open for as long as this runs.
    if unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&lock), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return 0; // already running
    }
    let mut screens = entries();
    enforce(&mut screens);
    sync_mirrors(&screens);
    let mut known: BTreeSet<String> = screens.iter().map(|e| e.id.clone()).collect();
    let events = match sway::Sway::connect().and_then(|s| s.subscribe(r#"["output"]"#)) {
        Ok(events) => events,
        Err(e) => {
            eprintln!("displays: sway: {e}");
            return 1;
        }
    };
    for _ in events {
        std::thread::sleep(std::time::Duration::from_millis(300)); // a plug-in comes as a burst of events
        let mut screens = entries();
        enforce(&mut screens);
        sync_mirrors(&screens);
        // (the tablet's virtual screen, tablet.sh, has its own notification)
        let tablet = tablet_name();
        for e in &screens {
            if !known.contains(&e.id) && !e.internal && Some(&e.name) != tablet.as_ref() {
                let e = e.clone();
                std::thread::spawn(move || offer(&e));
            }
        }
        known = screens.iter().map(|e| e.id.clone()).collect();
    }
    1 // sway went away
}

/// `desk displays --watch`.
pub fn run(args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        Some("--watch") => watch(),
        _ => {
            eprintln!("usage: desk displays --watch   (the window is desk-ui displays)");
            2
        }
    }
}

// ── duplicating ───────────────────────────────────────────────────────────
// sway can't show one output on two screens, so "Duplicate" runs wl-mirror:
// a fullscreen window on each other screen showing a live copy of screen 1.

/// Which copies Duplicate wants: {target screen: source screen}.
pub fn mirror_targets(screens: &[Screen], duplicate: bool, have_wl_mirror: bool) -> HashMap<String, String> {
    let on: Vec<&Screen> = screens.iter().filter(|e| e.active).collect();
    if !duplicate || on.len() < 2 || !have_wl_mirror {
        return HashMap::new();
    }
    on[1..].iter().map(|e| (e.name.clone(), on[0].name.clone())).collect()
}

/// A wl-mirror copy, from its command line: (target, source).
pub fn mirror_of(args: &[String]) -> Option<(String, String)> {
    let prog = Path::new(args.first()?).file_name()?.to_str()?;
    let at = args.iter().position(|a| a == "--fullscreen-output")?;
    (prog == "wl-mirror").then(|| Some((args.get(at + 1)?.clone(), args.last()?.clone()))).flatten()
}

/// The wl-mirror copies running now: {target: (pid, source)}.
pub fn mirrors() -> HashMap<String, (i32, String)> {
    let mut found = HashMap::new();
    for entry in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Ok(pid) = entry.file_name().to_string_lossy().parse::<i32>() else { continue };
        let Ok(raw) = std::fs::read(entry.path().join("cmdline")) else { continue };
        let Ok(text) = String::from_utf8(raw) else { continue };
        let args: Vec<String> = text.split('\0').map(String::from).collect();
        let args = &args[..args.len().saturating_sub(1)];
        if let Some((target, source)) = mirror_of(args) {
            found.insert(target, (pid, source));
        }
    }
    found
}

pub fn have(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|path| std::env::split_paths(&path).any(|d| {
        let p = d.join(program);
        std::fs::metadata(&p).is_ok_and(|m| m.is_file() && std::os::unix::fs::PermissionsExt::mode(&m.permissions()) & 0o111 != 0)
    }))
}

/// Starts or stops wl-mirror to match the Duplicate setting. The window and
/// the watcher both call this, so it's locked against starting one twice.
pub fn sync_mirrors(screens: &[Screen]) {
    let Ok(lock) = std::fs::File::create(paths::runtime().join("displays-mirror.lock")) else { return };
    // SAFETY: flock on a file this function holds open; released on close.
    unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&lock), libc::LOCK_EX) };
    let duplicate = load_state(&state_path())["duplicate"].as_bool().unwrap_or(false);
    let want = mirror_targets(screens, duplicate, have("wl-mirror"));
    let running = mirrors();
    for (target, (pid, source)) in &running {
        if want.get(target) != Some(source) {
            // SAFETY: a plain signal to a process of ours.
            unsafe { libc::kill(*pid, libc::SIGTERM) };
        }
    }
    let mut started = false;
    for (target, source) in &want {
        if running.get(target).map(|r| &r.1) != Some(source) {
            crate::run::detached(&["wl-mirror", "--fullscreen-output", target, source]);
            started = true;
        }
    }
    for _ in 0..if started { 20 } else { 0 } {
        // until they show up, for the next caller
        let now = mirrors();
        if want.keys().all(|t| now.contains_key(t)) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

// ── tablet screen (tablet.sh) ─────────────────────────────────────────────

/// The tablet's virtual screen while its stream runs.
pub fn tablet_output() -> Option<String> {
    let rt = paths::runtime();
    let pid: u32 = std::fs::read_to_string(rt.join("tablet-wayvnc.pid")).ok()?.trim().parse().ok()?;
    Path::new(&format!("/proc/{pid}")).exists().then(tablet_name).flatten()
}

/// Who is watching on `port`: the remote addresses of its established
/// connections, from the kernel's TCP table (/proc/net/tcp; IPv4 only, as
/// wayvnc listens). Over USB, adb connects from 127.0.0.1.
pub fn viewers(tcp: &str, port: u16) -> Vec<String> {
    tcp.lines().skip(1).filter_map(|line| {
        let f: Vec<&str> = line.split_whitespace().collect();
        let (local, remote, state) = (f.get(1)?, f.get(2)?, f.get(3)?);
        let lport = u16::from_str_radix(local.split(':').nth(1)?, 16).ok()?;
        if *state != "01" || lport != port {
            return None; // 01: established
        }
        let addr = u32::from_str_radix(remote.split(':').next()?, 16).ok()?;
        Some(std::net::Ipv4Addr::from(addr.swap_bytes()).to_string())
    }).collect()
}

pub fn tablet_viewers() -> Vec<String> {
    viewers(&std::fs::read_to_string("/proc/net/tcp").unwrap_or_default(), 5900)
}

/// The tablet over USB, from tablet.sh's watcher ("serial state" lines):
/// "linked", "allow" (USB debugging not yet allowed on it), "stuck" (adb
/// offline: needs a replug), or None (nothing plugged in).
pub fn usb_state(text: &str) -> Option<&'static str> {
    let states: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty())
        .filter_map(|l| l.split_whitespace().last()).collect();
    if states.contains(&"device") {
        Some("linked")
    } else if states.contains(&"unauthorized") {
        Some("allow")
    } else if states.contains(&"offline") {
        Some("stuck")
    } else {
        None
    }
}

pub fn tablet_usb() -> Option<&'static str> {
    usb_state(&std::fs::read_to_string(paths::runtime().join("tablet-usb")).ok()?)
}

/// The password in wayvnc's config.
pub fn password_in(config: &str) -> String {
    config.lines().find_map(|l| l.strip_prefix("password=")).unwrap_or("").to_string()
}

/// wayvnc's config with a new password.
pub fn with_password(config: &str, password: &str) -> String {
    config.lines().map(|l| if l.starts_with("password=") { format!("password={password}") } else { l.to_string() })
        .collect::<Vec<_>>().join("\n") + "\n"
}

/// Why a password can't be used, if it can't.
pub fn password_problem(password: &str) -> Option<&'static str> {
    if password.chars().count() < 6 {
        Some("The password needs at least 6 characters.")
    } else if password != password.trim() || password.contains('\n') {
        Some("No spaces at the start or end, please.")
    } else {
        None
    }
}

/// Which of QUALITIES the tablet's settings file picks.
pub fn quality_in(text: &str) -> usize {
    let mode = mode_in(text);
    QUALITIES.iter().position(|q| q.0 == mode || tablet_size(q.0, true) == mode).unwrap_or(0)
}

/// Whether the tablet's settings file stands it upright (taller than wide).
pub fn portrait_in(text: &str) -> bool {
    let mode = mode_in(text);
    let (w, h) = mode.split_once('x').unwrap_or_default();
    w.parse::<i64>().unwrap_or(0) < h.parse::<i64>().unwrap_or(0)
}

fn mode_in(text: &str) -> String {
    text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == "MODE")
        .map_or(QUALITIES[0].0.to_string(), |(_, v)| v.trim().to_string())
}

/// "WxH", or "HxW" upright.
fn tablet_size(mode: &str, portrait: bool) -> String {
    match mode.split_once('x') {
        Some((w, h)) if portrait => format!("{h}x{w}"),
        _ => mode.to_string(),
    }
}

/// The tablet screen's size for a quality: upright, width and height
/// swapped, so the stream itself is tall and fills a tablet held that way.
pub fn tablet_mode(index: usize, portrait: bool) -> String {
    tablet_size(QUALITIES[index].0, portrait)
}

/// Where the display settings open (sway's outputs): the screen with the
/// active window, the tablet's too, else the first screen that's on.
pub fn open_on(outputs: &Value) -> Option<String> {
    let active: Vec<&Value> = outputs.as_array().into_iter().flatten()
        .filter(|o| o["active"].as_bool().unwrap_or(false)).collect();
    active.iter().find(|o| o["focused"].as_bool().unwrap_or(false)).or(active.first())
        .and_then(|o| o["name"].as_str()).map(String::from)
}

/// What streams the tablet's screen (tablet.sh's STREAM): wayvnc for a VNC
/// app such as AVNC, or Sunshine for Moonlight (hardware video, smoother).
pub const STREAMS: [(&str, &str); 2] = [("vnc", "VNC (AVNC)"), ("moonlight", "Moonlight (Sunshine)")];

/// The stream chosen in the tablet's settings file (an index into STREAMS).
pub fn stream_in(text: &str) -> usize {
    let value = text.lines().filter_map(|l| l.split_once('=')).find(|(k, _)| k.trim() == "STREAM")
        .map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    STREAMS.iter().position(|s| s.0 == value).unwrap_or(0)
}

/// The tablet's settings file: quality, orientation and stream.
pub fn tablet_file(quality: usize, portrait: bool, stream: usize) -> String {
    format!("# Written by desk-ui displays: the tablet screen's settings\nMODE={}\nSCALE={}\nSTREAM={}\n",
            tablet_mode(quality, portrait), fmt_g(QUALITIES[quality].1), STREAMS[stream].0)
}

/// This laptop's address on the network (no packet is sent).
pub fn local_address() -> String {
    std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| {
        s.connect("1.1.1.1:9")?;
        s.local_addr()
    }).map_or("this laptop's address".into(), |a| a.ip().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    // tests/fixtures/displays/python-decisions.json: what displays.py
    // decided (recorded from it at commit b1b6470, with sway's outputs,
    // its state and the tablet's screen stood in for).
    fn record() -> Value {
        let p = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/displays/python-decisions.json");
        serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
    }

    /// A screen as the record has it (Python's dict).
    fn plain(e: &Screen) -> Value {
        json!({"id": e.id, "name": e.name, "active": e.active, "internal": e.internal,
               "modes": e.modes.iter().map(|m| [m.0, m.1, m.2]).collect::<Vec<_>>(), "label": e.label,
               "vrr": e.vrr, "hdr": e.hdr, "mode": [e.mode.0, e.mode.1, e.mode.2], "scale": e.scale,
               "transform": e.transform, "x": e.x, "y": e.y, "number": e.number})
    }

    fn plains(screens: &[Screen]) -> Value {
        Value::Array(screens.iter().map(plain).collect())
    }

    fn screens_of(sc: &Value) -> Vec<Screen> {
        let state = if sc["state"].as_object().is_some_and(|o| !o.is_empty()) { sc["state"].clone() } else { json!({}) };
        let mut state = state;
        if !state["outputs"].is_object() { state["outputs"] = json!({}); }
        if !state["disabled"].is_array() { state["disabled"] = json!([]); }
        entries_from(&sc["outputs"], &state, sc["tablet"].as_str())
    }

    fn after_header(text: &str) -> Vec<&str> {
        text.lines().filter(|l| !l.starts_with('#')).collect()
    }

    #[test]
    fn reads_and_sets_up_screens_as_displays_py_did() {
        for sc in record()["scenarios"].as_array().unwrap() {
            let name = sc["name"].as_str().unwrap();
            let screens = screens_of(sc);
            assert_eq!(plains(&screens), sc["entries"], "{name}: entries");
            let got: Vec<Value> = screens.iter().map(|e| json!([size(e).0, size(e).1])).collect();
            assert_eq!(Value::from(got), sc["sizes"], "{name}: sizes");
            let got: Vec<String> = screens.iter().map(command).collect();
            assert_eq!(json!(got), sc["commands"], "{name}: commands");
            assert_eq!(json!(apply_commands(&screens)), sc["apply"], "{name}: apply");
            let disabled: Vec<String> = sc["state"]["disabled"].as_array().into_iter().flatten()
                .filter_map(|v| v.as_str().map(String::from)).collect();
            assert_eq!(json!(enforce_commands(&mut screens_of(sc), &disabled)), sc["enforce"], "{name}: enforce");
        }
    }

    #[test]
    fn saves_as_displays_py_did() {
        for sc in record()["scenarios"].as_array().unwrap() {
            let name = sc["name"].as_str().unwrap();
            let mut state = sc["state"].clone();
            if !state.is_object() { state = json!({}); }
            if !state["outputs"].is_object() { state["outputs"] = json!({}); }
            if !state["disabled"].is_array() { state["disabled"] = json!([]); }
            let (got, outputs) = saved(&screens_of(sc), None, state.clone());
            // Since then the tablet's entry is marked, and its line keeps only
            // where it goes (the_saved_layout_keeps_only_where_the_tablet_goes).
            let tablets: Vec<String> = screens_of(sc).iter().filter(|e| e.label == TABLET).map(|e| e.id.clone()).collect();
            let now = |want: &Value| {
                let mut want = want.clone();
                for id in &tablets { want["outputs"][id]["tablet"] = json!(true); }
                want
            };
            let lines: Vec<String> = after_header(sc["saved_outputs"].as_str().unwrap()).into_iter().map(|l| {
                match tablets.iter().find(|id| l.starts_with(&format!("output \"{id}\" "))) {
                    Some(id) => {
                        let w: Vec<&str> = l.split(' ').collect();
                        let at = |k: &str| w[w.iter().position(|x| *x == k).unwrap() + 1];
                        let pos = w.iter().position(|x| *x == "pos").unwrap();
                        format!("output \"{id}\" pos {} {} transform {}", w[pos + 1], w[pos + 2], at("transform"))
                    }
                    None => l.to_string(),
                }
            }).collect();
            // (numbers compared as numbers: Python kept 1 where this keeps 1.0)
            assert_eq!(normal(&got), normal(&now(&sc["saved_state"])), "{name}: state");
            assert_eq!(after_header(&outputs), lines, "{name}: outputs");
            let (got, _) = saved(&screens_of(sc), Some(false), state);
            assert_eq!(normal(&got), normal(&now(&sc["saved_state_dup_false"])), "{name}: state, duplicate off");
        }
    }

    fn normal(v: &Value) -> Value {
        match v {
            Value::Number(n) => json!(n.as_f64()),
            Value::Array(a) => Value::Array(a.iter().map(normal).collect()),
            Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), normal(v))).collect()),
            v => v.clone(),
        }
    }

    #[test]
    fn the_windows_changes_as_displays_py_made_them() {
        for sc in record()["scenarios"].as_array().unwrap() {
            let name = sc["name"].as_str().unwrap();
            for (index, want) in sc["multi"].as_array().unwrap().iter().enumerate() {
                let mut screens = screens_of(sc);
                let (duplicate, selected) = multi(&mut screens, index);
                assert_eq!(plains(&screens), want["screens"], "{name}: multi {index}");
                assert_eq!(json!(duplicate), want["duplicate"], "{name}: multi {index}: duplicate");
                assert_eq!(json!(selected), want["selected"], "{name}: multi {index}: selected");
            }
            for want in sc["set"].as_array().unwrap() {
                let mut screens = screens_of(sc);
                let v = &want["value"];
                let change = match want["key"].as_str().unwrap() {
                    "active" => Change::Active(v.as_bool().unwrap()),
                    "scale" => Change::Scale(v.as_f64().unwrap()),
                    "transform" => Change::Transform(v.as_str().unwrap().into()),
                    "mode" => Change::Mode(mode_of(v).unwrap()),
                    k => panic!("{k}"),
                };
                set(&mut screens, want["id"].as_str().unwrap(), change.clone());
                assert_eq!(normal(&plains(&screens)), normal(&want["screens"]), "{name}: {change:?} on {}", want["id"]);
            }
            for want in sc["set_size"].as_array().unwrap() {
                let screens = screens_of(sc);
                let e = screens.iter().find(|e| e.id == want["id"].as_str().unwrap()).unwrap();
                let wh = (want["wh"][0].as_i64().unwrap(), want["wh"][1].as_i64().unwrap());
                let m = with_size(e, wh);
                assert_eq!(json!([m.0, m.1, m.2]), want["mode"], "{name}: size {wh:?}");
            }
            for want in sc["layout"].as_array().unwrap() {
                let screens = screens_of(sc);
                let (w, h) = (want["size"][0].as_f64().unwrap(), want["size"][1].as_f64().unwrap());
                let (boxes, view) = layout(&screens, w, h, None);
                let got: Vec<Value> = boxes.iter().map(|b| json!([screens[b.0].id, b.1, b.2, b.3, b.4])).collect();
                assert_eq!(Value::from(got), want["boxes"], "{name}: boxes");
                let wv: Vec<f64> = want["view"].as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
                assert_eq!([view.k, view.ox, view.oy], [wv[0], wv[1], wv[2]], "{name}: view");
                let mut hits = Vec::new();
                for px in (0..w as i64).step_by(37) {
                    for py in (0..h as i64).step_by(23) {
                        hits.push(json!(hit(&boxes, view, px as f64, py as f64).map(|i| screens[i].id.clone())));
                    }
                }
                assert_eq!(Value::from(hits), want["hits"], "{name}: hits");
            }
        }
    }

    #[test]
    fn snaps_and_tidies_as_displays_py_did() {
        let r = record();
        for (n, c) in r["snaps"].as_array().unwrap().iter().enumerate() {
            let i = |k: &str| c[k].as_i64().unwrap();
            let others: Vec<Rect> = c["others"].as_array().unwrap().iter()
                .map(|o| (o[0].as_i64().unwrap(), o[1].as_i64().unwrap(), o[2].as_i64().unwrap(), o[3].as_i64().unwrap())).collect();
            let at = snap(i("x"), i("y"), i("w"), i("h"), &others);
            assert_eq!(json!([at.0, at.1]), c["at"], "snap {n}: {c}");
        }
        for (n, c) in r["tidies"].as_array().unwrap().iter().enumerate() {
            let mut screens: Vec<Screen> = c["screens"].as_array().unwrap().iter().map(|s| Screen {
                id: s["id"].as_str().unwrap().into(), name: String::new(), active: s["active"].as_bool().unwrap(),
                internal: false, modes: Vec::new(), label: String::new(), vrr: None, hdr: None,
                mode: mode_of(&s["mode"]).unwrap(), scale: s["scale"].as_f64().unwrap(),
                transform: s["transform"].as_str().unwrap().into(),
                x: s["x"].as_i64().unwrap(), y: s["y"].as_i64().unwrap(), number: 0,
            }).collect();
            tidy(&mut screens, c["moved"].as_u64().map(|m| m as usize));
            let got: Vec<Value> = screens.iter().map(|e| json!([e.x, e.y])).collect();
            assert_eq!(Value::from(got), c["after"], "tidy {n}");
        }
    }

    #[test]
    fn rate_labels_as_displays_py_wrote_them() {
        for (r, label) in record()["rates"].as_object().unwrap() {
            assert_eq!(rate(r.parse().unwrap()), label.as_str().unwrap());
        }
    }

    #[test]
    fn numbers_as_pythons_g() {
        for (v, s) in [(1.0, "1"), (1.5, "1.5"), (1.25, "1.25"), (1.3333333, "1.33333"), (150.0, "150"),
                       (133.33333, "133.333"), (2.0, "2"), (0.5, "0.5"), (175.0, "175")] {
            assert_eq!(fmt_g(v), s, "{v}");
        }
    }

    fn screen(id: &str, number: usize, active: bool) -> Screen {
        Screen { id: id.into(), name: id.into(), active, internal: number == 1, modes: vec![(2560, 1600, 165000), (2560, 1600, 60000), (1920, 1200, 60000)],
                 label: format!("Screen {id}"), vrr: None, hdr: None, mode: (2560, 1600, 165000), scale: 1.5,
                 transform: "normal".into(), x: 0, y: 0, number }
    }

    #[test]
    fn multiple_displays_choices() {
        let mut s = vec![screen("a", 1, true), screen("b", 2, true), screen("c", 3, false)];
        let (options, pick) = multi_options(&s, false);
        assert_eq!(options, ["Extend these displays", "Duplicate 1: Screen a", "Show only on 1: Screen a",
                             "Show only on 2: Screen b", "Show only on 3: Screen c"]);
        assert_eq!(pick, 0);
        assert_eq!(multi_options(&s, true).1, 1);
        s[0].active = false;
        assert_eq!(multi_options(&s, true).1, 3);
        s[2].active = true;
        assert_eq!(mirror_hint(&s), "Screens 3 show a copy of screen 2 (Screen b), scaled to fit, with black bars if the shapes differ.".replace("Screens 3 show", "Screen 3 shows"));
        s[0].active = true;
        assert_eq!(mirror_hint(&s), "Screens 2, 3 show a copy of screen 1 (Screen a), scaled to fit, with black bars if the shapes differ.");
    }

    #[test]
    fn settings_lists() {
        let mut e = screen("a", 1, true);
        assert_eq!(sizes(&e).1, ["2560 × 1600  (Recommended)", "1920 × 1200"]);
        e.mode = (1280, 800, 60000);
        assert_eq!(sizes(&e).1, ["1280 × 800  (Recommended)", "2560 × 1600", "1920 × 1200"]);
        e.mode = (2560, 1600, 120000);
        assert_eq!(rates(&e), [165000, 120000, 60000]);
        assert_eq!(scales(&e).1, ["100%", "125%", "150%", "175%", "200%", "250%", "300%"]);
        e.scale = 1.3333333;
        assert_eq!(scales(&e).1[1..3], ["125%".to_string(), "133.333%".to_string()]);
        e.transform = "flipped-90".into();
        assert_eq!(orientations(&e).last().unwrap(), &("flipped-90".to_string(), "Flipped 90".to_string()));
        assert_eq!(orientations(&screen("b", 2, true)).len(), 4);
    }

    #[test]
    fn the_offer_says_what_was_plugged_in() {
        let mut e = screen("HDMI-A-1", 2, true);
        e.label = "Dell U2720Q".into();
        e.mode = (3840, 2160, 59997);
        assert_eq!(offer_text(&e), "Dell U2720Q (HDMI-A-1), 3840×2160 at 60 Hz");
        e.mode.2 = 74500; // Python's round: half to even
        assert_eq!(offer_text(&e), "Dell U2720Q (HDMI-A-1), 3840×2160 at 74 Hz");
        e.active = false;
        assert_eq!(offer_text(&e), "Dell U2720Q (HDMI-A-1) is off");
    }

    #[test]
    fn mirrors_from_command_lines() {
        let args = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
        assert_eq!(mirror_of(&args("/usr/bin/wl-mirror --fullscreen-output HDMI-A-1 eDP-1")),
                   Some(("HDMI-A-1".into(), "eDP-1".into())));
        assert_eq!(mirror_of(&args("wl-mirror eDP-1")), None);
        assert_eq!(mirror_of(&args("vim --fullscreen-output a b")), None);
        let s = vec![screen("a", 1, true), screen("b", 2, true), screen("c", 3, true)];
        let want = mirror_targets(&s, true, true);
        assert_eq!(want.len(), 2);
        assert_eq!(want["b"], "a");
        assert!(mirror_targets(&s, true, false).is_empty());
        assert!(mirror_targets(&s[..1], true, true).is_empty());
    }

    #[test]
    fn tablet_helpers() {
        let tcp = "  sl  local_address rem_address   st tx_queue rx_queue\n\
           0: 00000000:170C 00000000:0000 0A 00000000:00000000 00:00000000 00000000\n\
           1: 0100007F:170C 0100007F:9C40 01 00000000:00000000 00:00000000 00000000\n\
           2: 6400000A:170C 2A00000A:D431 01 00000000:00000000 00:00000000 00000000\n\
           3: 6400000A:01BB 2A00000A:D432 01 00000000:00000000 00:00000000 00000000\n";
        assert_eq!(viewers(tcp, 5900), ["127.0.0.1", "10.0.0.42"]);
        assert_eq!(usb_state("ABC device\n"), Some("linked"));
        assert_eq!(usb_state("ABC unauthorized\nDEF offline\n"), Some("allow"));
        assert_eq!(usb_state("DEF offline\n"), Some("stuck"));
        assert_eq!(usb_state("\n"), None);
        let config = "address=0.0.0.0\nusername=tablet\npassword=old pass\nenable_auth=true";
        assert_eq!(password_in(config), "old pass");
        assert_eq!(with_password(config, "new"), "address=0.0.0.0\nusername=tablet\npassword=new\nenable_auth=true\n");
        assert_eq!(password_problem("short"), Some("The password needs at least 6 characters."));
        assert_eq!(password_problem(" spaced "), Some("No spaces at the start or end, please."));
        assert_eq!(password_problem("goodpass"), None);
        assert_eq!(quality_in("# c\nMODE=2400x1602\nSCALE=1.5\n"), 1);
        assert_eq!(quality_in(""), 0);
        assert_eq!(tablet_file(2, false, 0), "# Written by desk-ui displays: the tablet screen's settings\nMODE=3200x2136\nSCALE=2\nSTREAM=vnc\n");
    }

    #[test]
    fn opens_on_the_screen_with_the_active_window() {
        let outputs = |focused: &str| json!([
            {"name": "eDP-1", "active": true, "focused": focused == "eDP-1"},
            {"name": "HDMI-A-1", "active": true, "focused": focused == "HDMI-A-1"},
            {"name": "HEADLESS-1", "active": true, "focused": focused == "HEADLESS-1"},
            {"name": "DP-1", "active": false, "focused": false}
        ]);
        assert_eq!(open_on(&outputs("HDMI-A-1")).as_deref(), Some("HDMI-A-1"));
        // The tablet too: its window being the active one means you're on it.
        assert_eq!(open_on(&outputs("HEADLESS-1")).as_deref(), Some("HEADLESS-1"));
        // None focused (sway starting): the first screen that's on.
        assert_eq!(open_on(&outputs("")).as_deref(), Some("eDP-1"));
        assert_eq!(open_on(&json!([])), None);
    }

    #[test]
    fn the_tablet_can_stand_upright() {
        // Portrait: the same sizes with width and height swapped, so the
        // stream itself is tall and fills a tablet held upright.
        assert_eq!(tablet_mode(0, false), "1600x1068");
        assert_eq!(tablet_mode(0, true), "1068x1600");
        assert_eq!(tablet_mode(2, true), "2136x3200");
        assert_eq!(tablet_file(1, true, 0), "# Written by desk-ui displays: the tablet screen's settings\nMODE=1602x2400\nSCALE=1.5\nSTREAM=vnc\n");
        assert_eq!(quality_in("MODE=1602x2400\nSCALE=1.5\n"), 1, "a portrait size is still that quality");
        assert!(portrait_in("MODE=2136x3200\n"));
        assert!(!portrait_in("MODE=3200x2136\n"));
        assert!(!portrait_in(""), "landscape until chosen");
    }

    #[test]
    fn the_tablet_streams_with_vnc_or_moonlight() {
        assert_eq!(STREAMS.map(|s| s.0), ["vnc", "moonlight"], "tablet.sh's STREAM values");
        assert_eq!(stream_in(""), 0, "VNC until chosen");
        assert_eq!(stream_in("MODE=1600x1068\nSTREAM=moonlight\n"), 1);
        assert_eq!(stream_in("STREAM=something\n"), 0);
        let file = tablet_file(2, true, 1);
        assert!(file.ends_with("MODE=2136x3200\nSCALE=2\nSTREAM=moonlight\n"), "{file}");
        // Each setting is read back on its own, so changing one keeps the others.
        assert_eq!((quality_in(&file), portrait_in(&file), stream_in(&file)), (2, true, 1));
    }

    #[test]
    fn the_saved_layout_keeps_only_where_the_tablet_goes() {
        // Its size and scale come from the tablet settings (tablet.sh): a
        // size in ~/.config/sway/outputs would put the old one back at every
        // reload. Its place and turn are kept.
        let outputs = json!([
            {"name": "eDP-1", "make": "BOE", "model": "Panel", "serial": "1", "active": true,
             "modes": [{"width": 2560, "height": 1600, "refresh": 165000}],
             "current_mode": {"width": 2560, "height": 1600, "refresh": 165000},
             "rect": {"x": 0, "y": 0, "width": 1706, "height": 1066}, "scale": 1.5, "transform": "normal"},
            {"name": "HEADLESS-1", "make": "Unknown", "model": "Unknown", "serial": "Unknown", "active": true,
             "modes": [], "current_mode": {"width": 1068, "height": 1600, "refresh": 60000},
             "rect": {"x": 1706, "y": 0, "width": 1068, "height": 1600}, "scale": 1.0, "transform": "normal"}
        ]);
        let screens = entries_from(&outputs, &json!({}), Some("HEADLESS-1"));
        let (state, lines) = saved(&screens, None, json!({"outputs": {}, "disabled": []}));
        assert_eq!(state["outputs"]["Unknown Unknown Unknown"]["tablet"], json!(true));
        assert!(state["outputs"]["BOE Panel 1"].get("tablet").is_none(), "only the tablet is marked");
        let line = lines.lines().find(|l| l.contains("Unknown Unknown Unknown")).unwrap();
        assert_eq!(line, "output \"Unknown Unknown Unknown\" pos 1706 0 transform normal");
        assert!(lines.contains("output \"BOE Panel 1\" mode 2560x1600@165.000Hz"), "other screens keep their size");
    }
}
