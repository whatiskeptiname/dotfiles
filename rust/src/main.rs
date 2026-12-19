//! desk: the bar's cells and the desktop's helpers, one command each:
//! `desk cpu` is the bar's CPU cell, and so on. (The GTK windows are
//! desk-ui.)

use desk::{aw, cava, clock, cpu, displays, gpu, media, meet, menu, theme};

const USAGE: &str = "usage: desk COMMAND
  aw-watcher  the ActivityWatch watcher for sway (runs until sway ends)
  cava        the bar's music visualiser (runs until the bar closes it)
  cpu         the bar's CPU cell (runs until the bar closes it)
  displays    --watch: applies the display settings as screens come and go
  gpu         the bar's GPU cell, once; --watch: for as long as the bar
              runs it; next: show the next GPU
  media       now|prev-button|next-button: the media cells;
              play-pause|previous|next: their clicks
  meet        --watch COMMANDS: runs sway COMMANDS on Google Meet's pop-out
              window when it opens (runs until sway ends)
  menu        out|in|light: open or close the volume, mic or brightness menu;
              --list: what they'd show; --restore-tuning: turn off again the
              sound tunings switched off in the menu (at login)
  pomodoro    status|--watch [SEP]: the bar's clock and pomodoro timer,
              once or for as long as the bar runs it
  theme       HUE: the bar's colours for a hue (degrees)";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("aw-watcher") => std::process::exit(aw::run()),
        Some("cava") => std::process::exit(cava::run()),
        Some("cpu") => cpu::run(),
        Some("displays") => std::process::exit(displays::run(&args[1..])),
        Some("gpu") => std::process::exit(gpu::run(&args[1..])),
        Some("media") => std::process::exit(media::run(&args[1..])),
        Some("meet") => std::process::exit(meet::run(&args[1..])),
        Some("menu") => std::process::exit(menu::run(&args[1..])),
        Some("pomodoro") => std::process::exit(clock::run(&args[1..])),
        Some("theme") => std::process::exit(theme::run(&args[1..])),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
