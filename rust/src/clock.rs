//! custom/pomodoro: the bar's clock, or the pomodoro countdown while a timer
//! runs. `desk pomodoro --watch [SEP]` is the cell: it runs for as long as the
//! bar does, updates on the second, and at once when pomodoro.sh (a click, the
//! panel) changes the state. `desk pomodoro status [SEP]` prints it once, the same as
//! `pomodoro.sh status`, which it can stand in for: the same state and
//! settings files, the same lock, the same alerts when a phase ends. The
//! tooltip's month calendar is built here instead of by cal(1).

use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use crate::paths;
use crate::watch::FileWatch;

const ICON_WORK: &str = "\u{f051b}"; // md-timer
const ICON_BREAK: &str = "\u{f0176}"; // md-coffee
const ICON_PAUSE: &str = "\u{f03e4}"; // md-pause
const ICON_READY: &str = "\u{f051f}"; // md-timer_sand
unsafe extern "C" {
    /// glibc's; the libc crate doesn't bind it on Linux.
    fn tzset();
}

const SOUNDS: &str = "/usr/share/sounds/freedesktop/stereo";

/// The timer's settings (pomodoro.sh's defaults, then the panel's file).
#[derive(Debug, Clone, PartialEq)]
pub struct Conf {
    pub work: i64,
    pub short: i64,
    pub long: i64,
    pub long_every: i64,
    pub sound: bool,
    pub autostart: bool,
}

impl Default for Conf {
    fn default() -> Self {
        Conf { work: 25, short: 5, long: 15, long_every: 4, sound: true, autostart: false }
    }
}

/// The settings file's KEY=value lines over the defaults (as pomodoro.sh
/// sourcing it would: later lines win, anything else is ignored).
pub fn conf(text: &str) -> Conf {
    let mut c = Conf::default();
    for line in text.lines() {
        let Some((key, value)) = line.trim().split_once('=') else { continue };
        let Ok(n) = value.trim().parse::<i64>() else { continue };
        match key.trim() {
            "WORK" => c.work = n,
            "SHORT" => c.short = n,
            "LONG" => c.long = n,
            "LONG_EVERY" => c.long_every = n,
            "SOUND" => c.sound = n == 1,
            "AUTOSTART" => c.autostart = n == 1,
            _ => {}
        }
    }
    c
}

/// The timer's state file: phase idle|work|short|long; status
/// running|paused|ready|""; end (epoch s, while running); left (s, while
/// paused or ready); view timer|clock; alt (the idle clock's long date).
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub phase: String,
    pub status: String,
    pub end: i64,
    pub left: i64,
    pub count: i64,
    pub view: String,
    pub alt: i64,
}

impl Default for State {
    fn default() -> Self {
        State { phase: "idle".into(), status: String::new(), end: 0, left: 0, count: 0,
                view: "timer".into(), alt: 0 }
    }
}

pub fn state(text: &str) -> State {
    let mut s = State::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else { continue };
        let n = || value.parse().unwrap_or(0);
        match key {
            "phase" => s.phase = value.into(),
            "status" => s.status = value.into(),
            "end" => s.end = n(),
            "left" => s.left = n(),
            "count" => s.count = n(),
            "view" => s.view = value.into(),
            "alt" => s.alt = n(),
            _ => {}
        }
    }
    s
}

pub fn state_text(s: &State) -> String {
    format!("phase={}\nstatus={}\nend={}\nleft={}\ncount={}\nview={}\nalt={}\n",
            s.phase, s.status, s.end, s.left, s.count, s.view, s.alt)
}

/// An alert for the end of a phase: title, body, sound file.
pub type Alert = (String, String, &'static str);

/// Moves past a phase whose end has passed, as pomodoro.sh's advance: work
/// rolls into a break; a finished break waits for a click (or with
/// autostart starts the next work session). The alert to show, if it moved.
pub fn advance(s: &mut State, c: &Conf, now: i64) -> Option<Alert> {
    if s.status != "running" || now < s.end {
        return None;
    }
    let alert = if s.phase == "work" {
        s.count += 1;
        s.phase = if s.count % c.long_every.max(1) == 0 { "long" } else { "short" }.into();
        let m = if s.phase == "long" { c.long } else { c.short };
        s.end = now + m * 60;
        (format!("Work session {} done", s.count), format!("Take a {m}-minute break."), "complete.oga")
    } else if c.autostart {
        s.phase = "work".into();
        s.end = now + c.work * 60;
        ("Break over".into(), format!("Work session {} started.", s.count + 1), "bell.oga")
    } else {
        s.phase = "work".into();
        s.status = "ready".into();
        s.left = c.work * 60;
        ("Break over".into(),
         "Middle-click the timer or open its panel to start the next work session.".into(), "bell.oga")
    };
    s.view = "timer".into();
    Some(alert)
}

/// Local time, as libc sees it (TZ is set before the first call).
pub struct Time(libc::tm);

impl Time {
    pub fn at(t: i64) -> Time {
        // SAFETY: localtime_r fills the tm it's given; an all-zero tm is valid.
        unsafe {
            let mut tm: libc::tm = std::mem::zeroed();
            libc::localtime_r(&(t as libc::time_t), &mut tm);
            Time(tm)
        }
    }

    /// strftime(3) with `format`.
    pub fn format(&self, format: &str) -> String {
        let Ok(f) = CString::new(format) else { return String::new() };
        let mut buf = vec![0u8; 256 + 4 * format.len()];
        // SAFETY: buf is writable for its length; f and the tm are valid.
        let n = unsafe { libc::strftime(buf.as_mut_ptr().cast(), buf.len(), f.as_ptr(), &self.0) };
        buf.truncate(n);
        String::from_utf8_lossy(&buf).into_owned()
    }
}

fn leap(y: i32) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

/// The month's calendar as cal(1) prints it (Sunday first, every line 20
/// wide), its blank lines left out and today in <b><u>: the tooltip's,
/// as pomodoro.sh's sed made it. `month_name` is its full name.
pub fn calendar(year: i32, month: u32, today: u32, weekday_today: u32, month_name: &str) -> String {
    let days = match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    };
    // The weekday (0 = Sunday) of the 1st.
    let first = (weekday_today + 35 - (today - 1) % 7) % 7;
    let head = format!("{month_name} {year}");
    let gap = 20usize.saturating_sub(head.chars().count());
    let mut lines = vec![
        format!("{}{head}{}", " ".repeat(gap.div_ceil(2)), " ".repeat(gap / 2)),
        "Su Mo Tu We Th Fr Sa".to_string(),
    ];
    let mut cells: Vec<String> = (0..first).map(|_| "  ".to_string()).collect();
    for d in 1..=days {
        let cell = format!("{d:>2}");
        cells.push(if d == today { format!("<b><u>{cell}</u></b>") } else { cell });
    }
    while !cells.len().is_multiple_of(7) {
        cells.push("  ".into());
    }
    lines.extend(cells.chunks(7).map(|w| w.join(" ")));
    lines.join("\n")
}

/// The cell for `s` at `now` (state already advanced): (text, class).
pub fn cell(s: &State, now: i64, sep: &str) -> (String, String) {
    let t = Time::at(now);
    let full = || t.format(&format!("%a, %Y-%m-%d · %H{sep}%M{sep}%S"));
    if s.phase == "idle" {
        let text = if s.alt == 1 { full() } else { t.format(&format!("%H{sep}%M{sep}%S")) };
        return (text, "idle".into());
    }
    let secs = (if s.status == "running" { s.end - now } else { s.left }).max(0);
    let (icon, class) = match s.status.as_str() {
        "paused" => (ICON_PAUSE, "paused"),
        "ready" => (ICON_READY, "ready"),
        _ if s.phase == "work" => (ICON_WORK, "work"),
        _ => (ICON_BREAK, "break"),
    };
    if s.view == "clock" {
        (format!("{icon} {}", full()), format!("{class} clock"))
    } else {
        (format!("{icon} {:02}{sep}{:02}", secs / 60, secs % 60), class.into())
    }
}

pub fn tooltip(now: i64) -> String {
    let t = Time::at(now);
    let cal = calendar(t.0.tm_year + 1900, (t.0.tm_mon + 1) as u32, t.0.tm_mday as u32,
                       t.0.tm_wday as u32, &t.format("%B"));
    format!("<big>{}</big>\n<tt><small>{cal}</small></tt>", t.format("%Y %B"))
}

pub fn json(text: &str, tooltip: &str, class: &str) -> String {
    serde_json::json!({"text": text, "tooltip": tooltip,
                       "class": class.split(' ').collect::<Vec<_>>(), "alt": class}).to_string()
}

fn conf_path() -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
    config.join("waybar-pomodoro.conf")
}

fn save(path: &Path, s: &State) {
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, state_text(s)).is_ok() {
        let _ = std::fs::rename(&tmp, path);
    }
}

fn alert(c: &Conf, (title, body, sound): &Alert) {
    let _ = std::process::Command::new("notify-send")
        .args(["-a", "Pomodoro", "-h", "string:x-canonical-private-synchronous:pomodoro", title, body])
        .stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
    if c.sound {
        crate::run::background(&["pw-play", &format!("{SOUNDS}/{sound}")]);
    }
}

/// The cell's line for now, after moving past a phase that has ended (with
/// its alert). The lock is pomodoro.sh's too, so a phase ends only once
/// however many bars and clicks there are. None without a runtime folder.
fn update(sep: &str) -> Option<String> {
    let dir = paths::runtime();
    let lock = std::fs::File::create(dir.join("waybar-pomodoro.lock")).ok()?;
    // SAFETY: flock on an open file; released when it closes.
    unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&lock), libc::LOCK_EX) };
    let path = state_path();
    let mut s = state(&std::fs::read_to_string(&path).unwrap_or_default());
    let c = conf(&std::fs::read_to_string(conf_path()).unwrap_or_default());
    // Not time(2): its clock can be a few ms behind, the previous second
    // right after a tick.
    let now = since_epoch().as_secs() as i64;
    if let Some(a) = advance(&mut s, &c, now) {
        alert(&c, &a);
        save(&path, &s);
    }
    let (text, class) = cell(&s, now, sep);
    Some(json(&text, &tooltip(now), &class))
}

fn state_path() -> PathBuf {
    paths::runtime().join("waybar-pomodoro")
}

fn since_epoch() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default()
}

/// The cell, for as long as the bar runs it.
fn watch(sep: &str) -> i32 {
    let file = FileWatch::new(&state_path());
    let mut last = String::new();
    loop {
        let Some(line) = update(sep) else { return 1 };
        if line != last {
            crate::cell::print(&line);
            last = line;
        }
        // To the next second, or a click.
        file.wait(Duration::from_nanos(1_000_000_000 - u64::from(since_epoch().subsec_nanos())));
    }
}

/// `desk pomodoro status|--watch [SEP]`.
pub fn run(args: &[String]) -> i32 {
    let sep = args.get(1).map_or(":", String::as_str);
    // SAFETY: still one thread; tzset and setlocale read what's set here.
    unsafe {
        std::env::set_var("TZ", "Asia/Kathmandu");
        tzset();
        libc::setlocale(libc::LC_TIME, c"".as_ptr());
    }
    match args.first().map(String::as_str) {
        Some("--watch") => watch(sep),
        Some("status") => update(sep).map_or(1, |line| {
            println!("{line}");
            0
        }),
        _ => {
            eprintln!("usage: desk pomodoro status|--watch [SEP]");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_matches_cal() {
        // December 2026: the 1st is a Tuesday; the 17th (a Thursday) marked.
        assert_eq!(calendar(2026, 12, 17, 4, "December"), [
            "    December 2026   ",
            "Su Mo Tu We Th Fr Sa",
            "       1  2  3  4  5",
            " 6  7  8  9 10 11 12",
            "13 14 15 16 <b><u>17</u></b> 18 19",
            "20 21 22 23 24 25 26",
            "27 28 29 30 31      ",
        ].join("\n"));
        // February 2026 fills four rows exactly; a one-digit day is marked
        // with its leading space, as cal does.
        assert_eq!(calendar(2026, 2, 6, 5, "February"), [
            "    February 2026   ",
            "Su Mo Tu We Th Fr Sa",
            " 1  2  3  4  5 <b><u> 6</u></b>  7",
            " 8  9 10 11 12 13 14",
            "15 16 17 18 19 20 21",
            "22 23 24 25 26 27 28",
        ].join("\n"));
        assert!(calendar(2026, 5, 1, 5, "May").starts_with("      May 2026      \n"));
        assert!(calendar(2024, 2, 29, 4, "February").ends_with("<b><u>29</u></b>      "));
    }

    #[test]
    fn work_rolls_into_a_break_and_every_fourth_is_long() {
        let c = Conf::default();
        let mut s = State { phase: "work".into(), status: "running".into(), end: 100, count: 3,
                            ..State::default() };
        assert_eq!(advance(&mut s, &c, 99), None);
        let a = advance(&mut s, &c, 100).unwrap();
        assert_eq!((s.phase.as_str(), s.count, s.end), ("long", 4, 100 + 15 * 60));
        assert_eq!(a.0, "Work session 4 done");
        assert_eq!(a.1, "Take a 15-minute break.");
    }

    #[test]
    fn a_finished_break_waits_unless_autostart() {
        let mut s = State { phase: "short".into(), status: "running".into(), end: 10, count: 1,
                            view: "clock".into(), ..State::default() };
        let mut t = s.clone();
        advance(&mut s, &Conf::default(), 20);
        assert_eq!((s.phase.as_str(), s.status.as_str(), s.left, s.view.as_str()),
                   ("work", "ready", 25 * 60, "timer"));
        let auto = Conf { autostart: true, work: 50, ..Conf::default() };
        assert_eq!(advance(&mut t, &auto, 20).unwrap().1, "Work session 2 started.");
        assert_eq!((t.status.as_str(), t.end), ("running", 20 + 50 * 60));
    }

    #[test]
    fn reads_the_panels_settings() {
        let c = conf("# Written by desk-ui pomodoro\nWORK=50\nSHORT=10\nLONG=20\nLONG_EVERY=3\nSOUND=0\nAUTOSTART=1\n");
        assert_eq!(c, Conf { work: 50, short: 10, long: 20, long_every: 3, sound: false, autostart: true });
    }

    #[test]
    fn countdown_and_classes() {
        let s = State { phase: "work".into(), status: "paused".into(), left: 754, ..State::default() };
        assert_eq!(cell(&s, 0, "∶"), (format!("{ICON_PAUSE} 12∶34"), "paused".into()));
        let s = State { phase: "short".into(), status: "running".into(), end: 5, ..State::default() };
        assert_eq!(cell(&s, 10, ":").0, format!("{ICON_BREAK} 00:00"));
        assert_eq!(json("a", "b", "work clock"),
                   r#"{"alt":"work clock","class":["work","clock"],"text":"a","tooltip":"b"}"#);
    }
}
