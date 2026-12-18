//! desk-ui: the desktop's GTK windows. Kept apart from desk so the bar's
//! cells don't load GTK.
//!   desk-ui menu [--daemon|out|in|light]   the bar's audio and brightness menus
//!   desk-ui pomodoro [--daemon|show]       the pomodoro panel (right-click the clock)
//!   desk-ui displays                       display settings ($mod+Shift+p)

mod displays;
mod menu;
mod pomodoro;
mod ui;

use menu::{Kind, Menu};
use pomodoro::Pomodoro;

const USAGE: &str = "usage: desk-ui menu [--daemon|out|in|light] | desk-ui pomodoro [--daemon|show] | desk-ui displays";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let arg = args.get(1).map_or("--daemon", String::as_str);
    let code = match args.first().map(String::as_str) {
        Some("menu") => menu_main(arg),
        Some("pomodoro") => pomodoro_main(arg),
        Some("displays") => displays::main(),
        _ => {
            eprintln!("{USAGE}");
            2
        }
    };
    std::process::exit(code);
}

/// The menu's process. desk menu sends SIGUSR1 for the output menu, SIGUSR2
/// for the mic menu, SIGWINCH for brightness.
fn menu_main(arg: &str) -> i32 {
    const KINDS: [Kind; 3] = [Kind::Out, Kind::In, Kind::Light];
    let first = Kind::parse(arg);
    if first.is_none() && arg != "--daemon" {
        eprintln!("{USAGE}");
        return 2;
    }
    let first = first.and_then(|k| KINDS.iter().position(|&x| x == k));
    ui::serve("bar-menu", first, &[libc::SIGUSR1, libc::SIGUSR2, libc::SIGWINCH],
              Menu::new, |m, i| m.toggle(KINDS[i]))
}

/// The pomodoro panel's process: pomodoro.sh panel sends SIGUSR1, or
/// starts it with `show` if it isn't running.
fn pomodoro_main(arg: &str) -> i32 {
    let first = match arg {
        "--daemon" => None,
        "show" => Some(0),
        _ => {
            eprintln!("{USAGE}");
            return 2;
        }
    };
    ui::serve("pomodoro-panel", first, &[libc::SIGUSR1], Pomodoro::new, |p, _| p.toggle())
}
