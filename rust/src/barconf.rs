//! The bar's config as burn-in.sh generated it for this boot
//! (/tmp/waybar-runtime.jsonc, or $WAYBAR_RUNTIME_CONFIG in tests).

use serde_json::Value;
use std::path::PathBuf;

pub fn runtime_path() -> PathBuf {
    std::env::var_os("WAYBAR_RUNTIME_CONFIG").map_or_else(|| "/tmp/waybar-runtime.jsonc".into(), PathBuf::from)
}

/// JSON with comments and trailing commas (waybar's .jsonc) made plain JSON:
/// drops // comments outside strings and commas before } or ].
pub fn strip_jsonc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut in_str = false;
    while let Some(c) = chars.next() {
        if in_str {
            out.push(c);
            if c == '\\' {
                if let Some(n) = chars.next() { out.push(n); }
            } else if c == '"' {
                in_str = false;
            }
        } else if c == '"' {
            in_str = true;
            out.push(c);
        } else if c == '/' && chars.peek() == Some(&'/') {
            for n in chars.by_ref() {
                if n == '\n' { out.push('\n'); break; }
            }
        } else {
            out.push(c);
        }
    }
    // Trailing commas.
    static COMMA: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r",(\s*[}\]])").unwrap());
    COMMA.replace_all(&out, "$1").into_owned()
}

/// The parsed config, or an empty object when it can't be read.
pub fn load(path: &std::path::Path) -> Value {
    std::fs::read_to_string(path).ok()
        .and_then(|t| serde_json::from_str(&strip_jsonc(&t)).ok())
        .unwrap_or_else(|| Value::Object(Default::default()))
}

pub fn runtime() -> Value {
    load(&runtime_path())
}

/// Whether the controls pill (volume, mic, brightness) is on the bar's
/// right (it flips per boot, see burn-in.sh).
pub fn controls_on_right(config: &Value) -> bool {
    config["modules-right"].as_array()
        .is_some_and(|m| m.iter().any(|v| v == "group/pill-controls"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn strips_comments_but_not_inside_strings() {
        let text = "{\n  // a comment\n  \"url\": \"http://x//y\", // trailing\n  \"a\": [1, 2,],\n}\n";
        let v: Value = serde_json::from_str(&strip_jsonc(text)).unwrap();
        assert_eq!(v, json!({"url": "http://x//y", "a": [1, 2]}));
    }

    #[test]
    fn keeps_escaped_quotes_in_strings() {
        let v: Value = serde_json::from_str(&strip_jsonc(r#"{"s": "a \"//\" b"}"#)).unwrap();
        assert_eq!(v["s"], "a \"//\" b");
    }

    #[test]
    fn reads_the_real_bar_config() {
        let v = load(&PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../waybar/config.jsonc")));
        assert!(v["pulseaudio"]["format-icons"].is_object());
    }

    #[test]
    fn finds_the_controls_on_the_right() {
        assert!(controls_on_right(&json!({"modules-left": ["group/pill-ws"],
            "modules-right": ["group/pill-media", "group/pill-controls", "group/pill-tray"]})));
    }

    #[test]
    fn finds_the_controls_on_the_left_when_flipped() {
        assert!(!controls_on_right(&json!({"modules-left": ["group/pill-tray", "group/pill-controls"],
            "modules-right": ["group/pill-system"]})));
    }
}
