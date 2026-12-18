//! Picks a cell's icon for a level the way waybar does, so a menu shows
//! the same icon as the bar (the brightness menu's sun: the backlight
//! cell's format-icons).

use serde_json::Value;

/// waybar's pick: percent / (100 / number of icons), integer, capped at
/// the last icon. One icon is always that icon; none is "".
pub fn level_icon(icons: &[String], percent: u32) -> String {
    if icons.is_empty() {
        return String::new();
    }
    let step = (100 / icons.len()).max(1) as u32;
    icons[((percent / step) as usize).min(icons.len() - 1)].clone()
}

/// A cell's format-icons as a list: a plain string is a list of one.
pub fn icons_of(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(|v| v.as_str().map(String::from)).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn suns() -> Vec<String> {
        ["low", "mid", "high"].map(String::from).to_vec()
    }

    #[test]
    fn three_steps_like_waybar() {
        let got: Vec<String> = [1, 32, 33, 65, 66, 99, 100].iter().map(|&p| level_icon(&suns(), p)).collect();
        assert_eq!(got, ["low", "low", "mid", "mid", "high", "high", "high"]);
    }

    #[test]
    fn one_icon_or_none() {
        assert_eq!(level_icon(&["sun".into()], 70), "sun");
        assert_eq!(level_icon(&[], 70), "");
    }

    #[test]
    fn reads_a_string_or_a_list() {
        assert_eq!(icons_of(Some(&serde_json::json!("sun"))), vec!["sun"]);
        assert_eq!(icons_of(Some(&serde_json::json!(["a", "b"]))), vec!["a", "b"]);
        assert!(icons_of(None).is_empty());
    }
}
