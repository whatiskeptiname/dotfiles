//! desk: the desktop's bar cells, panels and helpers (sway + waybar), in
//! one program. Each command is one piece: `desk cpu` is the bar's CPU
//! cell, and so on.

mod cell;
mod cpu;
mod fig;
mod sensors;

const USAGE: &str = "usage: desk COMMAND
  cpu    the bar's CPU cell (runs until the bar closes it)";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("cpu") => cpu::run(),
        _ => {
            eprintln!("{USAGE}");
            std::process::exit(2);
        }
    }
}
