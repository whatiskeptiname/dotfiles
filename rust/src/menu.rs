//! `desk menu out|in|light`: what clicking the volume, mic or brightness
//! cell runs. The menu (desk-ui menu) stays running so it opens at once:
//! this only signals it (SIGUSR1 out, SIGUSR2 in, SIGWINCH light), and
//! starts it if it isn't running. `desk menu --list` prints what the menus
//! would show; `desk menu --restore-tuning` (sway runs it at login) turns
//! off again the sound tunings switched off in the menu.

use crate::audio::{self, Direction};
use crate::{backlight, paths, run};

fn signal_for(which: &str) -> Option<i32> {
    match which {
        "out" => Some(libc::SIGUSR1),
        "in" => Some(libc::SIGUSR2),
        "light" => Some(libc::SIGWINCH),
        _ => None,
    }
}

/// The running menu's pid, if its pidfile names a live desk-ui.
fn running() -> Option<i32> {
    let pid: i32 = std::fs::read_to_string(paths::runtime().join("waybar-bar-menu.pid")).ok()?.trim().parse().ok()?;
    let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).ok()?;
    String::from_utf8_lossy(&cmdline).contains("desk-ui").then_some(pid)
}

fn list() {
    println!("light {} %", backlight::get());
    for d in [Direction::Out, Direction::In] {
        let l = audio::load(d);
        println!("{} level {}%", d.name(), l.level);
        println!("{} {}", d.name(), if l.sharing { "sharing" } else { "not sharing" });
        println!("{} {}", d.name(), if l.muted { "muted" } else { "not muted" });
        if let Some(t) = &l.tuning {
            println!("{} tuning {} {}", d.name(), t.name, if t.on { "on" } else { "off" });
        }
        for e in l.entries {
            println!("{} {} {} {} | {} {}", d.name(), if e.active { "*" } else { " " }, e.icon, e.label, e.device,
                     e.port.unwrap_or_default());
        }
    }
}

pub fn run(args: &[String]) -> i32 {
    let which = args.first().map_or("", String::as_str);
    if which == "--list" {
        list();
        return 0;
    }
    if which == "--restore-tuning" {
        audio::restore_tunings();
        return 0;
    }
    let Some(signal) = signal_for(which) else {
        eprintln!("usage: desk menu out|in|light|--list|--restore-tuning");
        return 2;
    };
    if let Some(pid) = running() {
        // SAFETY: kill only sends a signal.
        if unsafe { libc::kill(pid, signal) } == 0 {
            return 0;
        }
    }
    // Starting (or another click is starting it): desk-ui shows `which`
    // when it's up, and remembers clicks that come while it starts.
    run::detached(&[&paths::sibling("desk-ui").to_string_lossy(), "menu", which]);
    0
}
