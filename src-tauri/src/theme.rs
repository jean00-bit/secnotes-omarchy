//! Omarchy theme source: reads the current theme's `colors.toml` and tells every window
//! when it changes.
//!
//! Change detection polls the file every 2 s and compares the parsed `Tema`. Omarchy replaces
//! the whole `current` directory on a theme switch, so a watch on that directory would be lost;
//! a watch on `~/.local/state/omarchy` would fire on unrelated churn (clipboard, logs). Reading
//! one small file every 2 s is cheap and always sees the new theme.
use serde::Serialize;
use std::path::PathBuf;
use std::thread;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

pub const EV_TEMA_MUDOU: &str = "tema-mudou";
const POLL: Duration = Duration::from_secs(2);

/// Colors of the current Omarchy theme; field names match the `colors.toml` keys.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Tema {
    pub mode: String,
    pub background: String,
    pub foreground: String,
    pub accent: String,
    pub lighter_background: String,
    pub muted: String,
    pub selection: String,
    pub light_foreground: String,
}

/// Fallback dark theme, used per key when the file is missing or a value is invalid.
impl Default for Tema {
    fn default() -> Tema {
        Tema {
            mode: "dark".into(),
            background: "#121212".into(),
            foreground: "#bebebe".into(),
            accent: "#e68e0d".into(),
            lighter_background: "#1e1e1e".into(),
            muted: "#333333".into(),
            selection: "#2a2a2a".into(),
            light_foreground: "#8a8a8d".into(),
        }
    }
}

/// `$XDG_STATE_HOME/omarchy/current/theme/colors.toml`, or `~/.local/state/...`.
pub fn theme_path() -> PathBuf {
    let base = match std::env::var_os("XDG_STATE_HOME") {
        Some(v) if !v.is_empty() => PathBuf::from(v),
        _ => PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/state"),
    };
    base.join("omarchy/current/theme/colors.toml")
}

/// `#rrggbb` only.
fn is_hex(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn hex_or(table: &toml::Table, key: &str, fallback: &str) -> String {
    match table.get(key).and_then(|v| v.as_str()) {
        Some(s) if is_hex(s) => s.to_string(),
        _ => fallback.to_string(),
    }
}

/// Per-key fallback: each missing or invalid key takes its value from `Tema::default()`.
/// Unparseable TOML gives the whole default theme.
pub fn parse_tema(toml_text: &str) -> Tema {
    let d = Tema::default();
    let table: toml::Table = toml_text.parse().unwrap_or_default();
    Tema {
        mode: match table.get("mode").and_then(|v| v.as_str()) {
            Some(m @ ("dark" | "light")) => m.to_string(),
            _ => d.mode.clone(),
        },
        background: hex_or(&table, "background", &d.background),
        foreground: hex_or(&table, "foreground", &d.foreground),
        accent: hex_or(&table, "accent", &d.accent),
        lighter_background: hex_or(&table, "lighter_background", &d.lighter_background),
        muted: hex_or(&table, "muted", &d.muted),
        selection: hex_or(&table, "selection", &d.selection),
        light_foreground: hex_or(&table, "light_foreground", &d.light_foreground),
    }
}

pub fn load_tema() -> Tema {
    std::fs::read_to_string(theme_path()).map(|t| parse_tema(&t)).unwrap_or_default()
}

#[tauri::command]
pub fn tema() -> Tema {
    load_tema()
}

/// Emits `tema-mudou` (payload `Tema`) to all windows whenever the theme changes. Runs for
/// the whole app lifetime, not tied to unlock.
pub fn spawn_watch(app: AppHandle) {
    thread::spawn(move || {
        let mut last = load_tema();
        loop {
            thread::sleep(POLL);
            let now = load_tema();
            if now != last {
                let _ = app.emit(EV_TEMA_MUDOU, &now);
                last = now;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shape of a real `~/.local/state/omarchy/current/theme/colors.toml` (trimmed).
    const OMARCHY: &str = r##"mode = "dark"

accent = "#e68e0d"
selection = "#2a2a2a"
muted = "#333333"

background = "#121212"
dark_background = "#0d0d0d"
lighter_background = "#1e1e1e"

foreground = "#bebebe"
light_foreground = "#8a8a8d"

red = "#D35F5F"
yellow = "#b91c1c"
"##;

    #[test]
    fn parse_tema_reads_keys() {
        let t = parse_tema(OMARCHY);
        assert_eq!(t.mode, "dark");
        assert_eq!(t.accent, "#e68e0d");
        assert_eq!(t.selection, "#2a2a2a");
        assert_eq!(t.muted, "#333333");
        assert_eq!(t.background, "#121212");
        assert_eq!(t.lighter_background, "#1e1e1e");
        assert_eq!(t.foreground, "#bebebe");
        assert_eq!(t.light_foreground, "#8a8a8d");
    }

    #[test]
    fn parse_tema_falls_back_per_key() {
        let t = parse_tema(
            r##"mode = "purple"
background = "red"
foreground = "#ABCDEF"
accent = 5
"##,
        );
        assert_eq!(t.mode, "dark", "mode must be dark or light");
        assert_eq!(t.background, "#121212", "invalid hex falls back");
        assert_eq!(t.foreground, "#ABCDEF", "valid uppercase hex is kept");
        assert_eq!(t.accent, "#e68e0d", "non-string falls back");
        assert_eq!(t.muted, "#333333", "missing key falls back");
        assert_eq!(parse_tema("isto não é toml ][") , Tema::default());
    }

    #[test]
    fn parse_tema_light_mode_is_kept() {
        assert_eq!(parse_tema("mode = \"light\"\n").mode, "light");
    }
}
