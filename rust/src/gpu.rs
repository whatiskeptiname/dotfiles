//! custom/gpu: the shown GPU's usage, VRAM and temperature, every GPU in the
//! tooltip. `desk gpu --watch` is the cell: it runs for as long as the bar
//! does, reads the GPUs every 2 s and shows a click at once. `desk gpu`
//! prints it once, the same as gpu.sh, which it can stand in for (its cache
//! of the last stats is its own file).
//!
//! It must not wake a sleeping GPU: reading a PCI
//! device's config space (lspci, nvidia-smi) powers it up. GPU names come
//! from lspci once per boot (cached); the NVIDIA GPU is only queried while
//! it's already awake, and by --watch only every 10 s while the cell shows
//! another GPU (nvidia-smi is most of this cell's cost).
//!
//! `next` (the click) shows the next GPU at once: it moves the index and
//! marks the last stats for reuse. --watch sees the index change; a bar that
//! still runs the one-shot is asked for a redraw, which shows those stats.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::watch::FileWatch;
use crate::{fig, paths, sensors};

/// Must match format-icons in waybar/config.jsonc's custom/gpu module.
const ICON_INTEGRATED: &str = "\u{f0328}"; // md-layers
const ICON_DEDICATED: &str = "\u{f0fb2}"; // md-expansion_card_variant
const SIGNAL: i32 = 8; // the cell's "signal" in configs that run the one-shot
/// How often --watch reads the GPUs, and the NVIDIA one while not shown.
const EVERY: Duration = Duration::from_secs(2);
const NVIDIA_EVERY: Duration = Duration::from_secs(10);

/// One GPU's readings, as gpu.sh's "name|usage|vram_used|vram_total|temp"
/// ("asleep" in usage, the rest empty, for a GPU that's powered off).
#[derive(Debug, Clone, PartialEq)]
pub struct Gpu {
    pub stats: [String; 5],
    pub label: String,
    pub kind: String,
}

fn read(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim_end_matches('\n').to_string())
}

/// Sorted like a shell glob: `dir`'s entries whose names start with
/// `prefix`, joined with `rest`.
fn glob(dir: &str, prefix: &str, rest: &str) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).map(|d| {
        d.filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().starts_with(prefix))
            .map(|e| e.path().join(rest))
            .collect()
    }).unwrap_or_default();
    v.sort();
    v
}

fn on_path(program: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(program).is_file()))
}

/// The cached name for `key` (a PCI slot, or "nvidia") in the names file.
fn cached_name(cache: &Path, key: &str) -> Option<String> {
    let text = fs::read_to_string(cache).ok()?;
    text.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix('|').map(str::to_string))
        .filter(|n| !n.is_empty())
}

fn remember(cache: &Path, key: &str, name: &str) {
    use std::io::Write;
    if let Ok(mut f) = fs::OpenOptions::new().create(true).append(true).open(cache) {
        let _ = writeln!(f, "{key}|{name}");
    }
}

/// lspci's name for a device: "Advanced Micro Devices, Inc. [AMD/ATI] ..."
/// out of "05:00.0 VGA compatible controller: <name> (rev c1)".
pub fn lspci_name(line: &str) -> String {
    let rest = line.split_once(' ').map_or("", |(_, r)| r);
    let rest = rest.split_once(": ").map_or(rest, |(_, r)| r);
    rest.split_once(" (rev ").map_or(rest, |(n, _)| n).to_string()
}

fn gpu_name(cache: &Path, device: &Path, fallback: &str) -> String {
    let slot = device.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(n) = cached_name(cache, &slot) {
        return n;
    }
    let out = crate::run::output(&["lspci", "-s", &slot]);
    let name = out.lines().next().map(lspci_name).unwrap_or_default();
    if name.is_empty() {
        return fallback.into();
    }
    remember(cache, &slot, &name);
    name
}

fn amd_stats(cache: &Path, p: &Path) -> [String; 5] {
    let num = |f: &str| read(&p.join(f)).and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
    let usage = read(&p.join("gpu_busy_percent")).unwrap_or_else(|| "0".into());
    let (um, tm) = (num("mem_info_vram_used") / 1024 / 1024, num("mem_info_vram_total") / 1024 / 1024);
    let temp = glob("/sys/class/hwmon", "hwmon", "name").iter()
        .find(|n| read(n).as_deref() == Some("amdgpu"))
        .map(|n| {
            let raw = read(&n.with_file_name("temp1_input")).and_then(|s| s.trim().parse::<i64>().ok());
            (raw.unwrap_or(0) / 1000).to_string()
        })
        .unwrap_or_else(|| "N/A".into());
    let name = read(&p.join("product_name")).filter(|n| !n.is_empty()).unwrap_or_else(|| {
        gpu_name(cache, &fs::canonicalize(p).unwrap_or_else(|_| p.into()), "AMD GPU")
    });
    [name, usage, um.to_string(), tm.to_string(), temp]
}

/// nvidia-smi's csv line, its fields trimmed.
pub fn nvidia_line(line: &str) -> Option<[String; 5]> {
    if line.trim().is_empty() {
        return None;
    }
    let f: Vec<&str> = line.split(',').map(str::trim).collect();
    let at = |i: usize| f.get(i).copied().unwrap_or("").to_string();
    Some([at(0), at(1), at(2), at(3), at(4)])
}

/// The NVIDIA GPU: its PCI device, and what nvidia-smi last said.
struct Nvidia {
    dev: Option<PathBuf>,
    last: Option<([String; 5], Instant)>,
}

impl Nvidia {
    /// Its stats: from nvidia-smi, or with `reuse` its last answer while
    /// that's recent. Asleep is seen at once either way.
    fn stats(&mut self, cache: &Path, reuse: bool) -> Option<[String; 5]> {
        if let Some(d) = &self.dev
            && read(&d.join("power/runtime_status")).as_deref() != Some("active")
        {
            self.last = None;
            // Name as nvidia-smi last reported it (lspci would wake the GPU).
            let name = cached_name(cache, "nvidia").unwrap_or_else(|| "NVIDIA GPU".into());
            return Some([name, "asleep".into(), String::new(), String::new(), String::new()]);
        }
        if let Some((stats, at)) = &self.last
            && reuse && at.elapsed() < NVIDIA_EVERY
        {
            return Some(stats.clone());
        }
        let out = crate::run::output(&["nvidia-smi",
            "--query-gpu=name,utilization.gpu,memory.used,memory.total,temperature.gpu",
            "--format=csv,noheader,nounits"]);
        self.last = None;
        let stats = nvidia_line(out.lines().next().unwrap_or(""))?;
        if cached_name(cache, "nvidia").is_none() {
            remember(cache, "nvidia", &stats[0]);
        }
        self.last = Some((stats.clone(), Instant::now()));
        Some(stats)
    }

    /// Whether `gpu` is this one.
    fn is(&self, gpu: &Gpu) -> bool {
        self.last.as_ref().is_some_and(|(s, _)| s[0] == gpu.stats[0])
    }
}

/// "integrated" when the GPU's DRM device is the one the firmware booted
/// with (boot_vga=1): on hybrid laptops always the SoC/APU graphics. NVIDIA
/// is always dedicated.
fn kind(vendor: &str, path: Option<&Path>) -> String {
    let boot = path.and_then(|p| read(&p.join("boot_vga")));
    if vendor != "nvidia" && boot.as_deref() == Some("1") { "integrated" } else { "dedicated" }.into()
}

/// The card sway draws with: ("amd"|"nvidia"|"intel", its device dir).
fn active_card() -> (String, Option<PathBuf>) {
    // The lowest sway pid, as `pgrep -x sway | head -1`.
    let sway = fs::read_dir("/proc").ok().and_then(|d| {
        d.filter_map(|e| e.ok()?.file_name().to_str()?.parse::<u32>().ok())
            .filter(|p| read(Path::new(&format!("/proc/{p}/comm"))).as_deref() == Some("sway"))
            .min()
    });
    if let Some(pid) = sway {
        // In the shell glob's order (fd names sorted as text).
        let mut fds: Vec<String> = fs::read_dir(format!("/proc/{pid}/fd")).map(|d| {
            d.filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned())).collect()
        }).unwrap_or_default();
        fds.sort();
        for fd in fds {
            let Ok(target) = fs::read_link(format!("/proc/{pid}/fd/{fd}")) else { continue };
            let t = target.to_string_lossy();
            let Some(num) = t.find("/dev/dri/card").map(|i| &t[i + "/dev/dri/card".len()..]) else { continue };
            let card = PathBuf::from(format!("/sys/class/drm/card{num}/device"));
            match read(&card.join("vendor")).as_deref() {
                Some("0x1002") => return ("amd".into(), Some(card)),
                Some("0x10de") => return ("nvidia".into(), None),
                Some("0x8086") => return ("intel".into(), Some(card)),
                _ => {}
            }
        }
    }
    if let Some(f) = glob("/sys/class/drm", "card", "device/gpu_busy_percent").into_iter().find(|f| f.is_file()) {
        return ("amd".into(), f.parent().map(Path::to_path_buf));
    }
    if on_path("nvidia-smi") { ("nvidia".into(), None) } else { (String::new(), None) }
}

/// What doesn't change while the bar runs: the card sway draws with and the
/// NVIDIA GPU's device.
struct Sources {
    vendor: String,
    card: Option<PathBuf>,
    nvidia: Nvidia,
    smi: bool,
}

impl Sources {
    fn find() -> Sources {
        let dev = glob("/sys/bus/pci/devices", "", "").into_iter().find(|d| {
            read(&d.join("vendor")).as_deref() == Some("0x10de")
                && read(&d.join("class")).is_some_and(|c| c.starts_with("0x03"))
        });
        let (vendor, card) = active_card();
        Sources { vendor, card, nvidia: Nvidia { dev, last: None }, smi: on_path("nvidia-smi") }
    }

    /// Every GPU's stats, the one sway uses first; `reuse`: see Nvidia::stats.
    fn collect(&mut self, cache: &Path, reuse: bool) -> Vec<Gpu> {
        let card = self.card.as_deref();
        let mut gpus = Vec::new();
        let active = match self.vendor.as_str() {
            "amd" => card.map(|c| amd_stats(cache, c)),
            "nvidia" => self.nvidia.stats(cache, reuse),
            _ => None,
        };
        if let Some(stats) = active {
            gpus.push(Gpu { stats, label: "active".into(), kind: kind(&self.vendor, card) });
        }
        if self.vendor != "nvidia" && self.smi
            && let Some(stats) = self.nvidia.stats(cache, reuse)
        {
            gpus.push(Gpu { stats, label: "dedicated".into(), kind: "dedicated".into() });
        }
        for f in glob("/sys/class/drm", "card", "device/gpu_busy_percent") {
            let Some(dir) = f.parent().filter(|_| f.is_file()) else { continue };
            if card == Some(dir) {
                continue;
            }
            gpus.push(Gpu { stats: amd_stats(cache, dir), label: "dedicated".into(), kind: kind("amd", Some(dir)) });
        }
        gpus
    }
}

/// One GPU's tooltip section; `label` and `icon` may be empty.
pub fn section(stats: &[String; 5], label: &str, icon: &str) -> String {
    let [name, usage, um, tm, temp] = stats;
    let label = if label.is_empty() { String::new() } else { format!("  ({label})") };
    let icon = if icon.is_empty() { String::new() } else { format!("{icon} ") };
    if usage == "asleep" {
        return format!("{icon}{name}{label}\nAsleep (powered off)");
    }
    format!("{icon}{name}{label}\nGPU: {usage}%\nVRAM: {um}/{tm} MB\nTemp: {temp}°C")
}

/// The cell showing GPU `idx`, with `fans` (the fan line) under the GPUs.
pub fn render(gpus: &[Gpu], idx: usize, fans: Option<&str>) -> Value {
    let [_, usage, um, _, temp] = &gpus[idx].stats;
    // Fixed-width numbers, so the cell keeps its size; temperature dimmed.
    let text = if usage == "asleep" {
        "asleep ".to_string()
    } else {
        format!("{}% {}M <span alpha='55%'>{}°C</span> ", fig::pad(usage, 3), fig::pad(um, 4), fig::pad(temp, 2))
    };
    let mut tooltip = gpus.iter().enumerate().map(|(i, g)| {
        let label = if i == idx { format!("{}, shown", g.label) } else { g.label.clone() };
        section(&g.stats, &label, if g.kind == "integrated" { ICON_INTEGRATED } else { ICON_DEDICATED })
    }).collect::<Vec<_>>().join("\n\n");
    if let Some(f) = fans {
        tooltip += &format!("\n\n{f}");
    }
    json!({"text": text, "alt": gpus[idx].kind, "tooltip": tooltip})
}

fn save(path: &Path, gpus: &[Gpu]) {
    let v: Vec<Value> = gpus.iter().map(|g| json!({"stats": g.stats, "label": g.label, "kind": g.kind})).collect();
    let tmp = path.with_extension("tmp");
    if fs::write(&tmp, Value::from(v).to_string()).is_ok() {
        let _ = fs::rename(&tmp, path);
    }
}

fn load(path: &Path) -> Vec<Gpu> {
    let v: Value = fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    v.as_array().into_iter().flatten().filter_map(|g| {
        let s: Vec<String> = g["stats"].as_array()?.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect();
        Some(Gpu { stats: s.try_into().ok()?, label: g["label"].as_str()?.into(), kind: g["kind"].as_str()?.into() })
    }).collect()
}

/// Asks the bar to redraw the cell, as `pkill -RTMIN+8 -x waybar`.
fn refresh() {
    let Ok(dir) = fs::read_dir("/proc") else { return };
    for pid in dir.filter_map(|e| e.ok()?.file_name().to_str()?.parse::<i32>().ok()) {
        if read(Path::new(&format!("/proc/{pid}/comm"))).as_deref() == Some("waybar") {
            // SAFETY: sends a signal; SIGRTMIN() is a plain query.
            unsafe { libc::kill(pid, libc::SIGRTMIN() + SIGNAL) };
        }
    }
}

fn index(path: &Path) -> usize {
    read(path).and_then(|s| s.parse().ok()).unwrap_or(0)
}

fn line(gpus: &[Gpu], idx: usize) -> String {
    if gpus.is_empty() {
        return r#"{"text": "N/A", "tooltip": "No GPU detected"}"#.into();
    }
    let fans = sensors::fans(Path::new("/sys"));
    render(gpus, idx % gpus.len(), fans.as_deref()).to_string()
}

/// The cell, for as long as the bar runs it.
fn watch(state: &Path, names: &Path, cache: &Path, reuse: &Path) -> i32 {
    let clicks = FileWatch::new(state);
    let mut sources = Sources::find();
    let mut gpus: Vec<Gpu> = Vec::new();
    let mut last = String::new();
    let mut show = |gpus: &[Gpu]| {
        let new = line(gpus, index(state));
        if new != last {
            crate::cell::print(&new);
            last = new;
        }
    };
    loop {
        let shown = (!gpus.is_empty()).then(|| &gpus[index(state) % gpus.len()]);
        let nvidia_shown = shown.is_some_and(|g| sources.nvidia.is(g));
        let new = sources.collect(names, !nvidia_shown);
        if new.len() != gpus.len() {
            save(cache, &new); // `next` counts them there
        }
        gpus = new;
        show(&gpus);
        if clicks.wait(EVERY) {
            let _ = fs::remove_file(reuse); // for the one-shot only
            show(&gpus); // the last stats at once, then fresh ones
        }
    }
}

/// `desk gpu [next|--watch]`.
pub fn run(args: &[String]) -> i32 {
    let dir = paths::runtime();
    let (state, names, cache) = (dir.join("waybar-gpu-index"), dir.join("waybar-gpu-names"),
                                 dir.join("waybar-gpu-stats.json"));
    let reuse = dir.join("waybar-gpu-stats.json.reuse");
    let next = args.first().map(String::as_str) == Some("next");
    if args.first().map(String::as_str) == Some("--watch") {
        return watch(&state, &names, &cache, &reuse);
    }
    if next {
        let n = load(&cache).len();
        if n > 0 {
            let _ = fs::write(&state, format!("{}\n", (index(&state) + 1) % n));
            let _ = fs::write(&reuse, "");
            refresh();
            return 0;
        }
    }
    let mut gpus = Vec::new();
    if reuse.exists() {
        let _ = fs::remove_file(&reuse);
        gpus = load(&cache);
    }
    if gpus.is_empty() {
        gpus = Sources::find().collect(&names, false);
        save(&cache, &gpus);
    }
    if !next {
        println!("{}", line(&gpus, index(&state)));
    } else if !gpus.is_empty() {
        let _ = fs::write(&state, format!("{}\n", (index(&state) + 1) % gpus.len()));
        refresh();
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gpu(stats: [&str; 5], label: &str, kind: &str) -> Gpu {
        Gpu { stats: stats.map(String::from), label: label.into(), kind: kind.into() }
    }

    #[test]
    fn names_from_lspci_and_nvidia_smi() {
        assert_eq!(lspci_name("05:00.0 VGA compatible controller: Advanced Micro Devices, Inc. [AMD/ATI] Rembrandt [Radeon 680M] (rev c8)"),
                   "Advanced Micro Devices, Inc. [AMD/ATI] Rembrandt [Radeon 680M]");
        assert_eq!(nvidia_line("NVIDIA GeForce RTX 3060 Laptop GPU, 7, 12, 6144, 45").unwrap()[0],
                   "NVIDIA GeForce RTX 3060 Laptop GPU");
        assert_eq!(nvidia_line("  "), None);
    }

    #[test]
    fn reuses_nvidia_smis_answer_only_while_recent_and_not_shown() {
        let stats = ["RTX".to_string(), "7".into(), "12".into(), "6144".into(), "45".into()];
        let cache = Path::new("/nonexistent/names");
        let mut nv = Nvidia { dev: None, last: Some((stats.clone(), Instant::now())) };
        assert_eq!(nv.stats(cache, true), Some(stats.clone()));
        assert!(nv.is(&gpu(["RTX", "0", "0", "0", "0"], "dedicated", "dedicated")));
        assert!(!nv.is(&gpu(["Radeon", "0", "0", "0", "0"], "active", "integrated")));
        // Powered off since: said at once, and the old answer is forgotten.
        nv.dev = Some("/nonexistent/device".into());
        assert_eq!(nv.stats(cache, true).unwrap()[1], "asleep");
        assert!(nv.last.is_none());
    }

    #[test]
    fn renders_the_shown_gpu_and_every_section() {
        let gpus = [gpu(["AMD Radeon 680M", "9", "512", "2048", "48"], "active", "integrated"),
                    gpu(["NVIDIA GeForce RTX 3060", "asleep", "", "", ""], "dedicated", "dedicated")];
        let v = render(&gpus, 0, Some("Fans: off"));
        assert_eq!(v["text"], "\u{2007}\u{2007}9% \u{2007}512M <span alpha='55%'>48°C</span> ");
        assert_eq!(v["alt"], "integrated");
        assert_eq!(v["tooltip"], format!(
            "{ICON_INTEGRATED} AMD Radeon 680M  (active, shown)\nGPU: 9%\nVRAM: 512/2048 MB\nTemp: 48°C\n\n\
             {ICON_DEDICATED} NVIDIA GeForce RTX 3060  (dedicated)\nAsleep (powered off)\n\nFans: off"));
        assert_eq!(render(&gpus, 1, None)["text"], "asleep ");
    }
}
