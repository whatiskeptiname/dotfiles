//! custom/cpu: CPU usage and temperature on the bar ("12% 45°C"); hover
//! shows per-core usage, the average clock and the fans. Runs for as long
//! as the bar does and prints a line each second, instead of waybar
//! starting a script every second.

use crate::cell::Cell;
use crate::fig;
use crate::sensors;

/// The cell turns red (#custom-cpu.critical) at or above this, in °C.
pub const CRITICAL: u32 = 80;

/// One /proc/stat cpu line: its name ("cpu", "cpu0", ...), the sum of its
/// first eight counters, and idle + iowait.
#[derive(Debug, Clone, PartialEq)]
pub struct Times {
    pub name: String,
    pub total: u64,
    pub idle: u64,
}

/// The cpu lines of /proc/stat, the aggregate "cpu" line first.
pub fn parse_stat(stat: &str) -> Vec<Times> {
    stat.lines()
        .filter(|l| l.starts_with("cpu"))
        .filter_map(|l| {
            let mut f = l.split_whitespace();
            let name = f.next()?.to_string();
            let n: Vec<u64> = f.take(8).map(|x| x.parse().unwrap_or(0)).collect();
            let at = |i: usize| n.get(i).copied().unwrap_or(0);
            Some(Times { name, total: n.iter().sum(), idle: at(3) + at(4) })
        })
        .collect()
}

/// Usage in percent per line since `old`, rounded; 0 for a line `old`
/// doesn't have or when no time passed.
pub fn usage(old: &[Times], new: &[Times]) -> Vec<(String, u32)> {
    new.iter()
        .map(|t| {
            let pct = old.iter().find(|o| o.name == t.name).map_or(0, |o| {
                let dt = t.total.saturating_sub(o.total);
                let di = t.idle.saturating_sub(o.idle).min(dt);
                if dt == 0 { 0 } else { ((100 * (dt - di)) as f64 / dt as f64 + 0.5) as u32 }
            });
            (t.name.clone(), pct)
        })
        .collect()
}

/// Per-core usage, four to a row: "Core0    5%   Core1   12%   ...".
pub fn cores_block(usage: &[(String, u32)]) -> String {
    let mut out = String::new();
    for (c, (name, pct)) in usage.iter().filter(|(n, _)| n != "cpu").enumerate() {
        out += if c % 4 != 0 { "   " } else if c > 0 { "\n" } else { "" };
        out += &format!("Core{:<2} {pct:>3}%", &name[3..]);
    }
    out
}

/// The cell for these readings. `freq` is the average clock in GHz,
/// already formatted ("3.21"), or empty.
pub fn render(total: u32, temp: Option<u32>, freq: &str, fans: Option<&str>, cores: &str) -> Cell {
    // Temperature dimmed: the reading that matters is the usage.
    let mut text = format!("{}%", fig::pad(total, 3));
    let mut tooltip = format!("Total: {total}%  ·  {freq} GHz avg");
    if let Some(t) = temp {
        text += &format!(" <span alpha='55%'>{}°C</span>", fig::pad(t, 2));
        tooltip += &format!("  ·  {t}°C");
    }
    if let Some(f) = fans {
        tooltip += &format!("\n{f}");
    }
    tooltip += &format!("\n<tt><small>{cores}</small></tt>");
    let class = if temp.is_some_and(|t| t >= CRITICAL) { "critical" } else { "" };
    Cell { text, tooltip, class: class.into(), percentage: Some(total) }
}


/// Where the readings come from, found once: hwmon numbers only change
/// between boots.
struct Sources {
    temp: Option<std::path::PathBuf>,
    freqs: Vec<std::path::PathBuf>,
    sys: std::path::PathBuf,
}

impl Sources {
    fn find() -> Self {
        let sys = std::path::PathBuf::from("/sys");
        let temp = sensors::hwmon(&sys, "k10temp").map(|d| d.join("temp1_input"));
        let freqs = std::fs::read_dir("/sys/devices/system/cpu").map(|dir| {
            let mut v: Vec<_> = dir.filter_map(|e| e.ok().map(|e| e.path().join("cpufreq/scaling_cur_freq")))
                .filter(|p| p.exists()).collect();
            v.sort();
            v
        }).unwrap_or_default();
        Sources { temp, freqs, sys }
    }

    /// The average clock in GHz ("3.21"), or empty.
    fn freq(&self) -> String {
        let khz: Vec<u64> = self.freqs.iter().filter_map(|p| sensors::read_number(p)).collect();
        if khz.is_empty() { return String::new(); }
        format!("{:.2}", khz.iter().sum::<u64>() as f64 / khz.len() as f64 / 1e6)
    }
}

/// `desk cpu`: prints the cell every second, for as long as the bar runs it.
pub fn run() {
    let sources = Sources::find();
    let mut old = Vec::new();
    let mut last = String::new();
    loop {
        let new = parse_stat(&std::fs::read_to_string("/proc/stat").unwrap_or_default());
        if old.is_empty() {
            // Nothing to compare the first reading with: take the next one soon.
            old = new;
            std::thread::sleep(std::time::Duration::from_millis(200));
            continue;
        }
        let u = usage(&old, &new);
        let total = u.iter().find(|(n, _)| n == "cpu").map_or(0, |(_, p)| *p);
        // Tctl from k10temp, the CPU's own sensor.
        let temp = sources.temp.as_deref().and_then(sensors::read_number).map(|m| (m / 1000) as u32);
        let fans = sensors::fans(&sources.sys);
        let line = render(total, temp, &sources.freq(), fans.as_deref(), &cores_block(&u)).json();
        if line != last {
            crate::cell::print(&line);
            last = line;
        }
        old = new;
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = "cpu  100 0 100 700 100 0 0 0 0 0\n\
                       cpu0 50 0 50 350 50 0 0 0 0 0\n\
                       cpu1 50 0 50 350 50 0 0 0 0 0\n\
                       intr 12345\n";
    const NEW: &str = "cpu  200 0 200 1300 300 0 0 0 0 0\n\
                       cpu0 150 0 50 650 150 0 0 0 0 0\n\
                       cpu1 50 0 150 650 150 0 0 0 0 0\n";

    #[test]
    fn reads_the_cpu_lines() {
        let t = parse_stat(OLD);
        assert_eq!(t.len(), 3);
        assert_eq!(t[0], Times { name: "cpu".into(), total: 1000, idle: 800 });
        assert_eq!(t[1].name, "cpu0");
    }

    #[test]
    fn computes_usage_since_the_last_sample() {
        // cpu: 1000 more, 800 of it idle → 20%. cpu0: 500 more, 400 idle → 20%.
        let u = usage(&parse_stat(OLD), &parse_stat(NEW));
        assert_eq!(u, vec![("cpu".into(), 20), ("cpu0".into(), 20), ("cpu1".into(), 20)]);
    }

    #[test]
    fn rounds_half_up() {
        // 3 busy of 8 → 37.5% → 38 (cpu.sh adds 0.5 and truncates)
        let old = parse_stat("cpu 0 0 0 0 0 0 0 0\n");
        let new = parse_stat("cpu 3 0 0 5 0 0 0 0\n");
        assert_eq!(usage(&old, &new), vec![("cpu".into(), 38)]);
    }

    #[test]
    fn reads_zero_on_the_first_sample() {
        assert_eq!(usage(&[], &parse_stat(NEW))[0], ("cpu".into(), 0));
    }

    #[test]
    fn lays_out_four_cores_a_row() {
        let u: Vec<(String, u32)> = std::iter::once(("cpu".to_string(), 9))
            .chain((0..6).map(|i| (format!("cpu{i}"), i * 10))).collect();
        assert_eq!(cores_block(&u),
            "Core0    0%   Core1   10%   Core2   20%   Core3   30%\nCore4   40%   Core5   50%");
    }

    #[test]
    fn shows_usage_and_a_dimmed_temperature() {
        let c = render(7, Some(45), "3.21", Some("Fans: off"), "CORES");
        assert_eq!(c.text, "\u{2007}\u{2007}7% <span alpha='55%'>45°C</span>");
        assert_eq!(c.tooltip, "Total: 7%  ·  3.21 GHz avg  ·  45°C\nFans: off\n<tt><small>CORES</small></tt>");
        assert_eq!(c.class, "");
        assert_eq!(c.percentage, Some(7));
    }

    #[test]
    fn turns_critical_when_hot() {
        assert_eq!(render(50, Some(CRITICAL), "", None, "").class, "critical");
        assert_eq!(render(50, Some(CRITICAL - 1), "", None, "").class, "");
    }

    #[test]
    fn works_without_a_temperature_or_fans() {
        let c = render(100, None, "1.00", None, "X");
        assert_eq!(c.text, "100%");
        assert_eq!(c.tooltip, "Total: 100%  ·  1.00 GHz avg\n<tt><small>X</small></tt>");
    }
}
