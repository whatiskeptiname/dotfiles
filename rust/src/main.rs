//! desk: the desktop's bar cells, panels and helpers (sway + waybar), in
//! one program. Each command is one piece: `desk cpu` is the bar's CPU
//! cell, and so on.

mod cell;
mod cpu;
mod fig;
mod media;
mod sensors;
mod theme;

const USAGE: &str = "usage: desk COMMAND
  cpu    the bar's CPU cell (runs until the bar closes it)
  media  now|prev-button|next-button: the media cells;
         play-pause|previous|next: their clicks";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("cpu") => cpu::run(),
        Some("media") => std::process::exit(media::run(&args[1..])),
        Some("theme") => std::process::exit(theme::run(&args[1..])),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
