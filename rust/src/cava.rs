//! custom/cava, `desk cava`: cava's levels as rainbow bars while a player
//! is playing or paused, an empty cell otherwise. Runs for as long as the
//! bar does, but cava itself only while there's something to show. Draws
//! the same bars as cava-viz.sh, which it can stand in for.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use zbus::blocking::Connection;

use crate::{cell, media};

const BARS: [&str; 8] = ["▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
const RAINBOW: [&str; 8] = ["#ff2626", "#ffc826", "#92ff26", "#26ff5c", "#26ffff", "#265cff", "#9226ff", "#ff26c8"];
/// Frames between checks that the bar is still there, while the bars don't
/// move (cava runs at 30 a second).
const CHECK_EVERY: usize = 30;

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

/// Says over the returned channel whether a player is playing or paused
/// (the one the music cell shows): now, then each time a player changes.
fn playing() -> zbus::Result<mpsc::Receiver<bool>> {
    let conn = Connection::session()?;
    let (changed, changes) = mpsc::channel();
    media::watch(&conn, changed)?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || loop {
        if tx.send(media::pick(&media::players(&conn)).is_some()).is_err() || changes.recv().is_err() {
            return;
        }
        // A change usually comes as several signals: look once.
        std::thread::sleep(Duration::from_millis(30));
        while changes.try_recv().is_ok() {}
    });
    Ok(rx)
}

/// Runs cava and prints its frames until no player is left (true), or cava
/// ends or can't start (false).
fn bars(players: &mpsc::Receiver<bool>) -> bool {
    let config = std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config/cava/config");
    let Ok(mut cava) = Command::new("cava").arg("-p").arg(&config)
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
    else {
        return false;
    };
    let mut stopped = false;
    let mut last = String::new();
    for (n, line) in cava.stdout.take().map(BufReader::new).into_iter().flat_map(BufRead::lines).enumerate() {
        let Ok(line) = line else { break };
        if players.try_iter().last() == Some(false) {
            stopped = true;
            break;
        }
        if !line.is_empty() && line != last {
            // Not cell::print: it would exit without stopping cava.
            let mut out = std::io::stdout().lock();
            if writeln!(out, "{}", frame(&line)).and_then(|()| out.flush()).is_err() {
                break;
            }
            last = line;
        } else if n.is_multiple_of(CHECK_EVERY) && cell::gone() {
            break;
        }
    }
    let _ = cava.kill();
    let _ = cava.wait();
    stopped
}

/// `desk cava`.
pub fn run() -> i32 {
    let players = match playing() {
        Ok(p) => p,
        Err(e) => {
            eprintln!("desk cava: {e}");
            return 1;
        }
    };
    let mut blank = false;
    loop {
        match players.recv_timeout(Duration::from_secs(2)) {
            Ok(true) => {
                if !bars(&players) {
                    return 0;
                }
                cell::print("");
                blank = true;
            }
            Ok(false) if !blank => {
                cell::print("");
                blank = true;
            }
            Ok(false) => {}
            Err(mpsc::RecvTimeoutError::Timeout) if !cell::gone() => {}
            Err(_) => return 0,
        }
    }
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
