//! A waybar cell's update: one JSON line ("return-type": "json").

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Cell {
    pub text: String,
    pub tooltip: String,
    pub class: String,
    pub percentage: Option<u32>,
}

impl Cell {
    /// The line waybar reads: {"text", "tooltip", "class"[, "percentage"]}.
    pub fn json(&self) -> String {
        let mut v = serde_json::json!({"text": self.text, "tooltip": self.tooltip, "class": self.class});
        if let Some(p) = self.percentage {
            v["percentage"] = p.into();
        }
        v.to_string()
    }
}


/// Whether the bar has gone: it has closed its end of our output pipe.
/// For a cell with nothing to print, which wouldn't find out by writing.
pub fn gone() -> bool {
    let mut fd = libc::pollfd { fd: libc::STDOUT_FILENO, events: 0, revents: 0 };
    // SAFETY: one valid pollfd; a zero timeout returns at once.
    unsafe { libc::poll(&mut fd, 1, 0) };
    fd.revents & libc::POLLERR != 0
}

/// Sends a line to the bar. When the bar has gone (it closes the pipe on
/// restart or reload) there's no one left to update: exit quietly.
pub fn print(line: &str) {
    use std::io::Write;
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{line}").and_then(|()| out.flush()).is_err() {
        std::process::exit(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_one_json_line_with_escapes() {
        let cell = Cell { text: "12% <span alpha='55%'>45°C</span>".into(), tooltip: "a\n\"b\"".into(),
                          class: "critical".into(), percentage: Some(12) };
        let v: serde_json::Value = serde_json::from_str(&cell.json()).unwrap();
        assert!(!cell.json().contains('\n'));
        assert_eq!(v["text"], "12% <span alpha='55%'>45°C</span>");
        assert_eq!(v["tooltip"], "a\n\"b\"");
        assert_eq!(v["class"], "critical");
        assert_eq!(v["percentage"], 12);
    }

    #[test]
    fn leaves_out_a_missing_percentage() {
        let v: serde_json::Value = serde_json::from_str(&Cell::default().json()).unwrap();
        assert!(v.get("percentage").is_none());
    }
}
