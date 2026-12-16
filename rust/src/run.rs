//! Starting other programs without waiting on them or leaving zombies.

use std::os::unix::process::CommandExt;
use std::process::{Command, Stdio};

fn command(args: &[&str]) -> Command {
    let mut c = Command::new(args[0]);
    c.args(&args[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    c
}

/// Runs a quick command in the background (pactl, swaymsg, ...): nothing
/// waits on it, and a thread reaps it when it ends.
pub fn background(args: &[&str]) {
    if let Ok(mut child) = command(args).spawn() {
        std::thread::spawn(move || child.wait());
    }
}

/// Starts a program of its own (an app, a window) in a new session, so it
/// outlives whatever started it.
pub fn detached(args: &[&str]) {
    let mut c = command(args);
    // SAFETY: setsid is async-signal-safe, the only thing allowed here.
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            Ok(())
        });
    }
    if let Ok(mut child) = c.spawn() {
        std::thread::spawn(move || child.wait());
    }
}

/// A command's output, trimmed; empty when it fails.
pub fn output(args: &[&str]) -> String {
    Command::new(args[0]).args(&args[1..]).stderr(Stdio::null()).output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}
