//! Fixed-width numbers for bar cells, so a cell keeps its size as its value
//! changes (9% → 10% → 100%). style.css turns on tabular figures (every
//! digit the same width); `pad` fills unused digit places with a FIGURE
//! SPACE (U+2007), a blank exactly one digit wide.

pub const FIG: char = '\u{2007}';

/// `value` right-aligned to `width` characters with figure spaces.
pub fn pad(value: impl std::fmt::Display, width: usize) -> String {
    let s = value.to_string();
    let short = width.saturating_sub(s.chars().count());
    std::iter::repeat_n(FIG, short).chain(s.chars()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pads_short_numbers_with_figure_spaces() {
        assert_eq!(pad(9, 3), "\u{2007}\u{2007}9");
        assert_eq!(pad(45, 2), "45");
    }

    #[test]
    fn leaves_long_numbers_alone() {
        assert_eq!(pad(100, 2), "100");
    }
}
