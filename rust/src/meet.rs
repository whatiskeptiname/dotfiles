//! `desk meet --watch COMMANDS`: runs sway COMMANDS on Google Meet's pop-out
//! window when it opens. Chrome titles the pop-out after the meeting page
//! ("Meet - <meeting>", without the " - Google Chrome" of a browser window),
//! but a meeting started in a window of its own can carry that title too;
//! the pop-out is the one that asks for a small window. A for_window rule
//! can't look at that, so this follows sway's window events instead. Each
//! window gets the commands once, so a size it's dragged to stays.

use crate::{paths, sway};
use serde_json::Value;
use std::collections::BTreeSet;

/// Wider than this, a window isn't the pop-out. (Chrome opens a pop-out at
/// the page's size, about 300 wide for Meet; a browser or meeting window at
/// 800 and up.)
pub const MAX_POPOUT_WIDTH: i64 = 600;

/// Whether a window (a container of sway's tree) is Meet's pop-out.
pub fn is_popout(con: &Value) -> bool {
    let title = con["name"].as_str().unwrap_or("");
    let width = con["geometry"]["width"].as_i64().unwrap_or(0);
    con["app_id"].as_str() == Some("google-chrome")
        && title.starts_with("Meet - ")
        && !title.ends_with(" - Google Chrome")
        && width > 0
        && width <= MAX_POPOUT_WIDTH
}

fn watch(commands: &str) -> i32 {
    let Ok(lock) = std::fs::File::create(paths::runtime().join("meet-watch.lock")) else { return 1 };
    // SAFETY: flock on a file held open for as long as this runs.
    if unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&lock), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return 0; // already running
    }
    let events = match sway::Sway::connect().and_then(|s| s.subscribe(r#"["window"]"#)) {
        Ok(events) => events,
        Err(e) => {
            eprintln!("meet: sway: {e}");
            return 1;
        }
    };
    let mut done = BTreeSet::new();
    for event in events {
        let con = &event["container"];
        let Some(id) = con["id"].as_i64() else { continue };
        match event["change"].as_str() {
            Some("close") => {
                done.remove(&id);
            }
            // Chrome names the window a moment after it appears.
            Some("new" | "title") if !done.contains(&id) && is_popout(con) => {
                done.insert(id);
                let command = format!("[con_id={id}] {commands}");
                apply(&command);
                // Again in a moment: sway told the window its tiled size as it
                // appeared, and a floating window may take the size it then
                // confirms. (A for_window rule runs before that; this can't.)
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(300));
                    apply(&command);
                });
            }
            _ => {}
        }
    }
    1 // sway went away
}

fn apply(command: &str) {
    for e in sway::run(&[command.to_string()]) {
        eprintln!("meet: {e}");
    }
}

/// `desk meet`.
pub fn run(args: &[String]) -> i32 {
    match (args.first().map(String::as_str), args.get(1)) {
        (Some("--watch"), Some(commands)) => watch(commands),
        _ => {
            eprintln!("usage: desk meet --watch SWAY-COMMANDS");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn con(title: &str, width: i64) -> Value {
        json!({"app_id": "google-chrome", "name": title, "geometry": {"width": width, "height": 450}})
    }

    #[test]
    fn only_the_small_meet_window_is_the_popout() {
        assert!(is_popout(&con("Meet - abc-defg-hij", 300)));
        assert!(!is_popout(&con("Meet - abc-defg-hij", 1100)), "a meeting in a window of its own");
        assert!(!is_popout(&con("Meet - abc-defg-hij - Google Chrome", 300)), "a browser window");
        assert!(!is_popout(&con("Gmail", 300)));
        assert!(!is_popout(&con("Meet - abc-defg-hij", 0)), "size not known yet");
        let mut other = con("Meet - abc-defg-hij", 300);
        other["app_id"] = json!("firefox");
        assert!(!is_popout(&other));
    }
}
