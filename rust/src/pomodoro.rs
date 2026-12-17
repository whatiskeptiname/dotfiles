//! The pomodoro panel's logic, apart from its window (desk-ui pomodoro):
//! what it shows for the timer's state (pomodoro.sh info) and the settings
//! file it saves. The timer is pomodoro.sh's; the bar's cell (clock.rs)
//! moves it on when a phase ends.

use serde_json::Value;

pub const SKIP: &str = "\u{f04ad} Skip";
pub const RESET: &str = "\u{f0453} Reset";
const PAUSE: &str = "\u{f03e4} Pause";
const RESUME: &str = "\u{f040a} Resume";
const START: &str = "\u{f040a} Start";

/// A duration setting: key in pomodoro.sh (and its info), label, range, unit.
pub struct Setting {
    pub key: &'static str,
    pub label: &'static str,
    pub min: f64,
    pub max: f64,
    pub unit: &'static str,
}

pub const SETTINGS: [Setting; 4] = [
    Setting { key: "work", label: "Work", min: 1.0, max: 180.0, unit: "min" },
    Setting { key: "short", label: "Short break", min: 1.0, max: 60.0, unit: "min" },
    Setting { key: "long", label: "Long break", min: 1.0, max: 120.0, unit: "min" },
    Setting { key: "long_every", label: "Long break every", min: 2.0, max: 12.0, unit: "sessions" },
];

/// On/off settings: key, label.
pub const SWITCHES: [(&str, &str); 2] = [("sound", "Sound"), ("autostart", "Start work after a break")];

/// What the panel shows for one state of the timer.
#[derive(Debug, PartialEq)]
pub struct View {
    /// What's happening: "Work session 2", "Short break · paused", ...
    pub phase: String,
    /// The countdown, mm:ss.
    pub time: String,
    /// The countdown's colour class: work, break, paused, ready or none.
    pub kind: Option<&'static str>,
    /// Sessions done towards the long break, as ●●○○.
    pub dots: String,
    /// The start/pause button.
    pub primary: &'static str,
    /// Skip and Reset do something (not while idle).
    pub controls: bool,
}

fn int(info: &Value, key: &str) -> i64 {
    info[key].as_i64().unwrap_or(0)
}

pub fn view(info: &Value) -> View {
    let phase = info["phase"].as_str().unwrap_or("idle");
    let status = info["status"].as_str().unwrap_or("");
    let (secs, count) = (int(info, "remaining").max(0), int(info, "count"));
    let work = format!("Work session {}", count + 1);
    let name = match phase {
        "work" => work.clone(),
        "short" => "Short break".into(),
        "long" => "Long break".into(),
        _ => "Ready to focus".into(),
    };
    let text = match status {
        "paused" => format!("{name} · paused"),
        "ready" => format!("Break over · next: {work}"),
        _ => name,
    };
    let kind = match status {
        "running" if phase == "work" => Some("work"),
        "running" => Some("break"),
        "paused" => Some("paused"),
        "ready" => Some("ready"),
        _ => None,
    };
    let every = int(info, "long_every").max(1);
    let filled = if phase == "long" { every } else { count.rem_euclid(every) };
    View {
        phase: text,
        time: format!("{:02}:{:02}", secs / 60, secs % 60),
        kind,
        dots: "●".repeat(filled as usize) + &"○".repeat((every - filled) as usize),
        primary: match status { "running" => PAUSE, "paused" => RESUME, _ => START },
        controls: phase != "idle",
    }
}

/// The settings file pomodoro.sh reads: KEY=value lines, durations first.
pub fn conf_text(durations: &[(&str, i64)], switches: &[(&str, bool)]) -> String {
    let mut text = String::from("# Written by desk-ui pomodoro (rust/src/bin/desk-ui/pomodoro.rs)\n");
    for (key, value) in durations {
        text += &format!("{}={value}\n", key.to_uppercase());
    }
    for (key, on) in switches {
        text += &format!("{}={}\n", key.to_uppercase(), u8::from(*on));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn info(phase: &str, status: &str, remaining: i64, count: i64) -> Value {
        json!({"phase": phase, "status": status, "remaining": remaining, "count": count,
               "work": 25, "short": 5, "long": 15, "long_every": 4, "sound": 1, "autostart": 0})
    }

    #[test]
    fn idle_is_ready_to_focus() {
        assert_eq!(view(&info("idle", "", 1500, 0)), View {
            phase: "Ready to focus".into(), time: "25:00".into(), kind: None,
            dots: "○○○○".into(), primary: START, controls: false,
        });
    }

    #[test]
    fn a_running_work_session() {
        assert_eq!(view(&info("work", "running", 754, 1)), View {
            phase: "Work session 2".into(), time: "12:34".into(), kind: Some("work"),
            dots: "●○○○".into(), primary: PAUSE, controls: true,
        });
    }

    #[test]
    fn a_paused_break() {
        let v = view(&info("short", "paused", 65, 2));
        assert_eq!((v.phase.as_str(), v.time.as_str(), v.kind, v.primary), ("Short break · paused", "01:05", Some("paused"), RESUME));
    }

    #[test]
    fn a_running_break() {
        assert_eq!(view(&info("short", "running", 299, 1)).kind, Some("break"));
    }

    #[test]
    fn a_break_waiting_for_work_to_start() {
        let v = view(&info("short", "ready", 1500, 3));
        assert_eq!((v.phase.as_str(), v.kind, v.primary), ("Break over · next: Work session 4", Some("ready"), START));
    }

    #[test]
    fn the_long_break_fills_every_dot() {
        assert_eq!(view(&info("long", "running", 900, 4)).dots, "●●●●");
        assert_eq!(view(&info("work", "running", 900, 5)).dots, "●○○○");
    }

    #[test]
    fn saves_every_setting_for_pomodoro_sh() {
        let text = conf_text(&[("work", 50), ("short", 10), ("long", 20), ("long_every", 3)],
                             &[("sound", false), ("autostart", true)]);
        let lines: Vec<&str> = text.lines().collect();
        assert!(lines[0].starts_with("# "), "{text}");
        assert_eq!(&lines[1..], ["WORK=50", "SHORT=10", "LONG=20", "LONG_EVERY=3", "SOUND=0", "AUTOSTART=1"]);
        assert!(text.ends_with('\n'));
    }
}
