//! custom/cava, `desk cava`: cava's levels as rainbow bars while a player
//! is playing or paused, an empty cell otherwise. The same as cava-viz.sh,
//! which it can stand in for. Runs for as long as the bar does.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

const BARS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
const RAINBOW: [&str; 8] = ["#ff2626", "#ffc826", "#92ff26", "#26ff5c", "#26ffff", "#265cff", "#9226ff", "#ff26c8"];
/// Frames between checks of the player (cava runs at 30 a second).
const CHECK_EVERY: u32 = 30;

/// One frame of cava's raw output ("3;0;7;...;"), as bars.
pub fn frame(line: &str) -> String {
    let mut out = String::new();
    // A trailing ';' ends the last level, as `read -a` with IFS=';' reads it.
    let line = line.strip_suffix(';').unwrap_or(line);
    for (i, lvl) in line.split(';').enumerate() {
        let lvl = lvl.trim().parse::<i64>().unwrap_or(0).clamp(0, 7) as usize;
        out += &format!("<span foreground=\"{}\">{}</span>", RAINBOW[i % RAINBOW.len()], BARS[lvl]);
    }
    out
}

fn playing() -> bool {
    let out = crate::run::output(&["playerctl", "status"]);
    matches!(out.trim(), "Playing" | "Paused")
}

/// `desk cava`.
pub fn run() -> i32 {
    let config = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/cava/config");
    let Ok(mut cava) = Command::new("cava").arg("-p").arg(&config)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
    else {
        return 1;
    };
    let Some(levels) = cava.stdout.take() else { return 1 };
    let mut out = std::io::stdout().lock();
    let (mut tick, mut on) = (0u32, false);
    for line in BufReader::new(levels).lines() {
        let Ok(line) = line else { break };
        if line.is_empty() {
            continue;
        }
        if tick.is_multiple_of(CHECK_EVERY) {
            on = playing();
        }
        tick = (tick + 1) % 10000;
        let text = if on { frame(&line) } else { String::new() };
        // The bar has gone (closed the pipe): stop cava too.
        if writeln!(out, "{text}").and_then(|()| out.flush()).is_err() {
            break;
        }
    }
    let _ = cava.kill();
    let _ = cava.wait();
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_become_coloured_bars() {
        assert_eq!(frame("0;7;3;"), "<span foreground=\"#ff2626\">▁</span>\
            <span foreground=\"#ffc826\">█</span><span foreground=\"#92ff26\">▄</span>");
        // Out of range clamps; the colours repeat after eight.
        assert!(frame("9;-1;0;0;0;0;0;0;0").ends_with("<span foreground=\"#ff2626\">▁</span>"));
        assert!(frame("9;-1").starts_with("<span foreground=\"#ff2626\">█</span>"));
    }
}
