//! The bar's colours for a boot: from one hue, 5 shades for the system
//! side, 5 for the controls (140° away), the clock's colour (between the
//! two), and a shade per cell (5 system, 4 controls), a few degrees apart.
//! burn-in.sh picks the hue and writes the colours into the stylesheets.
//! Same maths as Python's colorsys.hls_to_rgb, so the colours match the
//! ones the bar had before.

/// The 20 colours for `hue` (degrees), in burn-in.sh's order: info shades,
/// control shades, clock, info cells, control cells.
pub fn colors(hue: f64) -> Vec<String> {
    // Control sits 140° from info: a distinct family, not an exact
    // complement (which would always RGB-blend to flat grey). The clock
    // takes the hue between the two.
    let control = avoid_red(hue + 140.0);
    let clock = avoid_red(hue + 70.0);
    let mut out: Vec<String> = Vec::with_capacity(20);
    for h in [hue, control] {
        out.extend((0..5).map(|i| shade(h / 360.0, 0.72 - f64::from(i) * 0.32 / 4.0, 0.62)));
    }
    out.push(shade(clock / 360.0, 0.62, 0.68));
    out.extend(steps(hue, &[-16.0, -8.0, 0.0, 8.0, 16.0]));
    out.extend(steps(control, &[-12.0, -4.0, 4.0, 12.0]));
    out
}

/// Python's float %, which takes the divisor's sign.
fn modulo(a: f64, b: f64) -> f64 {
    a.rem_euclid(b)
}

/// Nudges a hue away from red (0/360), which is kept for urgent windows.
fn avoid_red(h: f64) -> f64 {
    let h = modulo(h, 360.0);
    if !(15.0..=345.0).contains(&h) { modulo(h + 40.0, 360.0) } else { h }
}

/// A shade per cell, `offsets` degrees around `centre` at the brightest
/// lightness; the whole range slides away from red rather than one step
/// jumping out of the family.
fn steps(centre: f64, offsets: &[f64]) -> Vec<String> {
    let lo = offsets.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = offsets.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let centre = modulo(centre, 360.0).max(15.0 - lo).min(345.0 - hi);
    offsets.iter().map(|d| shade((centre + d) / 360.0, 0.72, 0.62)).collect()
}

/// "#rrggbb" for hue, lightness and saturation (each 0..1).
fn shade(h: f64, l: f64, s: f64) -> String {
    let (r, g, b) = hls_to_rgb(h, l, s);
    // Python's round(): halves go to the even number.
    let byte = |x: f64| (x * 255.0).round_ties_even() as u8;
    format!("#{:02x}{:02x}{:02x}", byte(r), byte(g), byte(b))
}

/// colorsys.hls_to_rgb, step for step.
fn hls_to_rgb(h: f64, l: f64, s: f64) -> (f64, f64, f64) {
    if s == 0.0 {
        return (l, l, l);
    }
    let m2 = if l <= 0.5 { l * (1.0 + s) } else { l + s - (l * s) };
    let m1 = 2.0 * l - m2;
    (channel(m1, m2, h + 1.0 / 3.0), channel(m1, m2, h), channel(m1, m2, h - 1.0 / 3.0))
}

fn channel(m1: f64, m2: f64, hue: f64) -> f64 {
    let hue = modulo(hue, 1.0);
    if hue < 1.0 / 6.0 {
        m1 + (m2 - m1) * hue * 6.0
    } else if hue < 0.5 {
        m2
    } else if hue < 2.0 / 3.0 {
        m1 + (m2 - m1) * (2.0 / 3.0 - hue) * 6.0
    } else {
        m1
    }
}

pub fn run(args: &[String]) -> i32 {
    match args.first().and_then(|h| h.parse::<f64>().ok()) {
        Some(h) => {
            println!("{}", colors(h).join(" "));
            0
        }
        None => {
            eprintln!("usage: desk theme HUE   (degrees)");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What the Python version printed, for every hue burn-in.sh picks
    /// from and some near red, where hues get nudged.
    const BEFORE: &[(u32, &str)] = &[
        (30, "#e4b88b #dca36a #d48f49 #c67a2f #a56627 #8be4d5 #6adcc9 #49d4bd #2fc6ad #27a590 #88e05c #e4a18b #e4ad8b #e4b98b #e4c58b #e4d18b #8be4c3 #8be4cf #8be4db #8be1e4"),
        (60, "#e4e48b #dcdc6a #d4d449 #c6c62f #a5a527 #8bc6e4 #6ab6dc #49a6d4 #2f94c6 #277ba5 #5ce072 #e4cc8b #e4d88b #e4e48b #d8e48b #cce48b #8bd8e4 #8bcce4 #8bc0e4 #8bb5e4"),
        (90, "#b8e48b #a3dc6a #8fd449 #7ac62f #66a527 #8b9ae4 #6a7ddc #4960d4 #2f48c6 #273ca5 #5ce0b4 #cfe48b #c3e48b #b8e48b #ace48b #a0e48b #8bace4 #8ba0e4 #8b94e4 #8e8be4"),
        (120, "#8be48b #6adc6a #49d449 #2fc62f #27a527 #a98be4 #906adc #7849d4 #612fc6 #5127a5 #5ccae0 #a3e48b #97e48b #8be48b #8be497 #8be4a3 #978be4 #a38be4 #af8be4 #bb8be4"),
        (150, "#8be4b8 #6adca3 #49d48f #2fc67a #27a566 #d58be4 #c96adc #bd49d4 #ad2fc6 #9027a5 #5c88e0 #8be4a0 #8be4ac #8be4b8 #8be4c3 #8be4cf #c38be4 #cf8be4 #db8be4 #e48be1"),
        (210, "#8bb8e4 #6aa3dc #498fd4 #2f7ac6 #2766a5 #e4b88b #dca36a #d48f49 #c67a2f #a56627 #b45ce0 #8bcfe4 #8bc3e4 #8bb8e4 #8bace4 #8ba0e4 #e4a68b #e4b28b #e4be8b #e4c98b"),
        (240, "#8b8be4 #6a6adc #4949d4 #2f2fc6 #2727a5 #e4a98b #dc906a #d47849 #c6612f #a55127 #e05cca #8ba3e4 #8b97e4 #8b8be4 #978be4 #a38be4 #e4a18b #e4ad8b #e4b98b #e4c58b"),
        (270, "#b88be4 #a36adc #8f49d4 #7a2fc6 #6627a5 #e4d58b #dcc96a #d4bd49 #c6ad2f #a59027 #e05c88 #a08be4 #ac8be4 #b88be4 #c38be4 #cf8be4 #e4c38b #e4cf8b #e4db8b #e1e48b"),
        (300, "#e48be4 #dc6adc #d449d4 #c62fc6 #a527a5 #c6e48b #b6dc6a #a6d449 #94c62f #7ba527 #e0ca5c #cc8be4 #d88be4 #e48be4 #e48bd8 #e48bcc #d8e48b #cce48b #c0e48b #b5e48b"),
        (330, "#e48bb8 #dc6aa3 #d4498f #c62f7a #a52766 #9ae48b #7ddc6a #60d449 #48c62f #3ca527 #e0b45c #e48bd1 #e48bc5 #e48bb9 #e48bad #e48ba1 #ace48b #a0e48b #94e48b #8be48e"),
        (0, "#e48b8b #dc6a6a #d44949 #c62f2f #a52727 #8be4a9 #6adc90 #49d478 #2fc661 #27a551 #cae05c #e4a18b #e4ad8b #e4b98b #e4c58b #e4d18b #8be497 #8be4a3 #8be4af #8be4bb"),
        (10, "#e49a8b #dc7d6a #d46049 #c6482f #a53c27 #8be4b8 #6adca3 #49d48f #2fc67a #27a566 #b4e05c #e4a18b #e4ad8b #e4b98b #e4c58b #e4d18b #8be4a6 #8be4b2 #8be4be #8be4c9"),
        (350, "#e48b9a #dc6a7d #d44960 #c62f48 #a5273c #8be49a #6adc7d #49d460 #2fc648 #27a53c #e0e05c #e48bd1 #e48bc5 #e48bb9 #e48bad #e48ba1 #8ee48b #8be494 #8be4a0 #8be4ac"),
        (200, "#8bc6e4 #6ab6dc #49a6d4 #2f94c6 #277ba5 #e48ba9 #dc6a90 #d44978 #c62f61 #a52751 #9e5ce0 #8bdee4 #8bd2e4 #8bc6e4 #8bbbe4 #8bafe4 #e48bc5 #e48bb9 #e48bad #e48ba1"),
    ];

    #[test]
    fn matches_the_python_colours() {
        for (hue, want) in BEFORE {
            assert_eq!(colors(f64::from(*hue)).join(" "), *want, "hue {hue}");
        }
    }
}
