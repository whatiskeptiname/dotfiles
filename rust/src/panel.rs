//! What the bar's panels (the menus, pomodoro) share, without GTK:
//!  - the squeeze they open with, out of the bar's edge (POP_CSS);
//!  - where a menu goes under the pointer (menu_start);
//!  - this boot's colours, read from the bar's stylesheet;
//!  - holding the cell that opened a panel in its hover look while the
//!    panel shows. The panels cover the whole output, bar included, so
//!    waybar sees the pointer leave the cell and would drop it; a rule
//!    added to the live stylesheet (and removed when the panel closes)
//!    keeps it lifted. Written in place, under the lock click.sh and
//!    battery-pulse.sh take for the same file.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

/// Panels squeeze out of the bar: a sliver at the bar's edge grows to full
/// size with a slight overshoot. Fully opaque all along: SwayFX blurs behind
/// whatever is drawn, so a fade would show the blurred area before the
/// panel. While a menu waits to learn where the pointer is it's a speck, so
/// no blurred area shows then either (not invisible: GTK sends a window with
/// nothing visible no pointer events).
pub const POP_CSS: &str = "
@keyframes squeeze-out {
    from { transform: scale(0.30, 0.06); }
    70%  { transform: scale(1.01, 1.03); }
    to   { transform: none; }
}
.panel.pop { animation: squeeze-out 180ms ease-out; }
.panel.pop.from-top { transform-origin: top; }
.panel.pop.from-bottom { transform-origin: bottom; }
.panel.placing { transform: scale(0.01); }
";

/// Left edge for a menu centred under the pointer, kept `margin` from the
/// output's edges.
pub fn menu_start(pointer_x: f64, menu_width: i32, output_width: i32, margin: i32) -> i32 {
    let left = (pointer_x - f64::from(menu_width) / 2.0).round_ties_even() as i32;
    left.min(output_width - menu_width - margin).max(margin)
}

/// This boot's colours, as burn-in.sh writes them into the bar's stylesheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub look: String,
    pub click: String,
    pub clock: String,
}

/// The colours from the stylesheet's text; the fallbacks for any missing.
pub fn theme_colors(css: &str) -> Theme {
    static LINES: std::sync::LazyLock<[regex::Regex; 3]> = std::sync::LazyLock::new(|| [
        regex::Regex::new(r"(?m)^@define-color look (#[0-9a-fA-F]{6});$").unwrap(),
        regex::Regex::new(r"(?m)^@define-color click (#[0-9a-fA-F]{6});$").unwrap(),
        regex::Regex::new(r"(?m)^#custom-pomodoro \{ color: (#[0-9a-fA-F]{6}); \}$").unwrap(),
    ]);
    let get = |i: usize, fallback: &str| LINES[i].captures(css)
        .map_or_else(|| fallback.to_string(), |c| c[1].to_string());
    Theme { look: get(0, "#7dcfa8"), click: get(1, "#c49cff"), clock: get(2, "#f0c674") }
}

pub fn runtime_css() -> PathBuf {
    std::env::var_os("WAYBAR_RUNTIME_CSS").map_or_else(|| "/tmp/waybar-runtime.css".into(), PathBuf::from)
}

/// This boot's colours, from the live stylesheet.
pub fn theme() -> Theme {
    theme_colors(&std::fs::read_to_string(runtime_css()).unwrap_or_default())
}

/// The rule holding a cell where hover puts it (style.css: rest 4px/4px,
/// hover 2px/6px, with the hover highlight), tagged with its owner.
pub fn hold_rule(selector: &str, owner: &str) -> String {
    format!("{selector} {{ margin-top: 2px; margin-bottom: 6px; background-color: @hover-bg; }} /* held by {owner} */")
}

/// The stylesheet with `owner`'s hold rule removed and, with a selector,
/// a new one added.
pub fn with_hold(css: &str, selector: Option<&str>, owner: &str) -> String {
    let mark = format!("/* held by {owner} */");
    let kept: Vec<&str> = css.split('\n').filter(|l| !l.ends_with(&mark)).collect();
    let kept = kept.join("\n");
    match selector {
        Some(s) => format!("{}\n{}\n", kept.trim_end_matches('\n'), hold_rule(s, owner)),
        None => kept,
    }
}

/// The output sway has focused: where a panel opens and (focus follows the
/// mouse) the one whose bar was clicked.
pub fn focused_output() -> Option<String> {
    let out = std::process::Command::new("swaymsg").args(["-t", "get_outputs", "-r"]).output().ok()?;
    let outputs: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    outputs.as_array()?.iter().find(|o| o["focused"] == true)?["name"].as_str().map(String::from)
}

/// Holds #cell lifted for `owner` (a panel's name), or with None releases
/// owner's hold. Only on the focused output's bar (waybar tags each bar's
/// window with its output's name): the other monitor's bar doesn't move.
pub fn hold_lifted(cell: Option<&str>, owner: &str) {
    let selector = cell.map(|c| match focused_output() {
        Some(o) => format!("window#waybar.{o} #{c}"),
        None => format!("#{c}"),
    });
    let lock_path = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").unwrap_or_else(|| "/tmp".into()))
        .join("waybar-css.lock");
    let Ok(lock) = File::create(lock_path) else { return };
    if lock.lock().is_err() { return; }
    let path = runtime_css();
    let Ok(text) = std::fs::read_to_string(&path) else { return };
    let kept = with_hold(&text, selector.as_deref(), owner);
    if kept != text {
        // In place (same file): waybar watches it.
        if let Ok(mut f) = OpenOptions::new().write(true).truncate(true).open(&path) {
            let _ = f.write_all(kept.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUNTIME: &str = "@define-color look #8be4b8;\n@define-color click #d58be4;\n#custom-pomodoro { color: #e4d58b; }\n";

    #[test]
    fn reads_this_boots_colours() {
        assert_eq!(theme_colors(RUNTIME), Theme { look: "#8be4b8".into(), click: "#d58be4".into(), clock: "#e4d58b".into() });
    }

    #[test]
    fn falls_back_without_them() {
        assert_eq!(theme_colors(""), Theme { look: "#7dcfa8".into(), click: "#c49cff".into(), clock: "#f0c674".into() });
    }

    #[test]
    fn ignores_other_pomodoro_rules() {
        let css = format!("#custom-pomodoro.work {{ color: #ffffff; }}\n{RUNTIME}");
        assert_eq!(theme_colors(&css).clock, "#e4d58b");
    }

    #[test]
    fn opens_centred_under_the_pointer() {
        assert_eq!(menu_start(1000.0, 320, 1706, 10), 840);
    }

    #[test]
    fn stays_on_screen_near_the_edges() {
        assert_eq!(menu_start(30.0, 320, 1706, 10), 10);
        assert_eq!(menu_start(1700.0, 320, 1706, 10), 1706 - 320 - 10);
    }

    #[test]
    fn holds_the_cell_where_hover_puts_it() {
        let rule = hold_rule("#pulseaudio", "bar-menu");
        assert!(rule.starts_with("#pulseaudio { "));
        assert!(rule.contains("margin-top: 2px; margin-bottom: 6px;"));
        assert!(rule.contains("background-color: @hover-bg;"));
        assert!(rule.ends_with("/* held by bar-menu */"));
    }

    #[test]
    fn replaces_only_its_own_hold() {
        let css = format!("a {{}}\n{}\n{}\n", hold_rule("#x", "bar-menu"), hold_rule("#y", "pomodoro"));
        let out = with_hold(&css, Some("#z"), "bar-menu");
        assert!(!out.contains("#x {"));
        assert!(out.contains("#y {") && out.contains("#z {"));
        let out = with_hold(&out, None, "bar-menu");
        assert!(!out.contains("#z {") && out.contains("#y {"));
        assert_eq!(with_hold("a {}\n", None, "bar-menu"), "a {}\n");
    }

    #[test]
    fn squeezes_out_of_the_bar_edge() {
        let body = &POP_CSS[POP_CSS.find("@keyframes squeeze-out").unwrap()..POP_CSS.find(".panel.pop {").unwrap()];
        assert!(!body.contains("opacity"), "a fade shows the blur behind the panel first");
        assert!(body.contains("from { transform: scale(0.30, 0.06); }"), "doesn't start as a sliver");
        assert!(POP_CSS.contains(".panel.pop.from-top { transform-origin: top; }"));
        assert!(POP_CSS.contains(".panel.pop.from-bottom { transform-origin: bottom; }"));
        assert!(POP_CSS.contains("animation: squeeze-out 180ms"));
        assert!(POP_CSS.contains(".panel.placing { transform: scale(0.01); }"), "the menu shows while placing");
    }
}
