//! desk: the desktop's bar cells, panels and helpers (sway + waybar).
//! This library is what the two programs share: `desk` (bar cells and
//! helpers, no GTK, so each cell stays small) and `desk-ui` (the GTK
//! windows: the bar's menus and panels).

pub mod audio;
pub mod aw;
pub mod backlight;
pub mod barconf;
pub mod cava;
pub mod cell;
pub mod clock;
pub mod cpu;
pub mod displays;
pub mod fig;
pub mod gpu;
pub mod levels;
pub mod media;
pub mod meet;
pub mod menu;
pub mod panel;
pub mod paths;
pub mod pomodoro;
pub mod run;
pub mod sensors;
pub mod sway;
pub mod theme;
pub mod watch;
