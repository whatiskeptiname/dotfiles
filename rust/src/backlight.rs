//! The screen's brightness, through brightnessctl.

/// The brightness in percent (brightnessctl -m: dev,class,raw,pct%,max).
pub fn get() -> u32 {
    crate::run::output(&["brightnessctl", "-m", "-c", "backlight"]).split(',').nth(3)
        .and_then(|p| p.trim_end_matches('%').parse().ok()).unwrap_or(50)
}

/// Sets it, without waiting.
pub fn set(percent: u32) {
    crate::run::background(&["brightnessctl", "-q", "-c", "backlight", "set", &format!("{percent}%")]);
}
