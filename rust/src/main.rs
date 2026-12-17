//! desk: the bar's cells and the desktop's helpers, one command each:
//! `desk cpu` is the bar's CPU cell, and so on. (The GTK windows are
//! desk-ui.)

use desk::{aw, cpu, displays, media, menu, theme};

const USAGE: &str = "usage: desk COMMAND
  aw-watcher  the ActivityWatch watcher for sway (runs until sway ends)
  cpu         the bar's CPU cell (runs until the bar closes it)
  displays    --watch: applies the display settings as screens come and go
  media       now|prev-button|next-button: the media cells;
              play-pause|previous|next: their clicks
  menu        out|in|light: open or close the volume, mic or brightness menu;
              --list: what they'd show
  theme       HUE: the bar's colours for a hue (degrees)";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("aw-watcher") => std::process::exit(aw::run()),
        Some("cpu") => cpu::run(),
        Some("displays") => std::process::exit(displays::run(&args[1..])),
        Some("media") => std::process::exit(media::run(&args[1..])),
        Some("menu") => std::process::exit(menu::run(&args[1..])),
        Some("theme") => std::process::exit(theme::run(&args[1..])),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
