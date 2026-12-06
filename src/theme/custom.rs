//! User themes loaded from the `themes/` folder next to `netmon_widget.toml`.
//!
//! Two formats are accepted:
//! * `*.toml` — native format: optional `name`, `extends` (a built-in theme id), `dark`,
//!   and a `[colors]` table with any subset of the seed keys (see `SEED_KEYS`).
//! * `*.yaml` / `*.yml` — base16 / base24 color schemes (tinted-theming), both the
//!   classic flat layout (`scheme:`, `base00:`) and the newer one (`name:`, `palette:`).
//!
//! The theme id stored in the config is the file stem, e.g. `themes/gruvbox.yaml` → `gruvbox`.

use super::{builtin_seed, contrast, seeded, Seed, Theme, ThemeMode};
use eframe::egui::Color32;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

#[derive(Debug, Clone)]
pub struct CustomTheme {
    pub id: String,
    pub name: String,
    pub theme: Theme,
}

#[derive(Default)]
struct Registry {
    themes: Vec<CustomTheme>,
    errors: Vec<String>,
}

static REGISTRY: RwLock<Registry> = RwLock::new(Registry {
    themes: Vec::new(),
    errors: Vec::new(),
});

pub fn themes_dir() -> PathBuf {
    crate::config::config_path().with_file_name("themes")
}

/// Rescans `themes/`. Cheap enough to call whenever the settings window opens.
pub fn reload() {
    let (themes, errors) = load_dir(&themes_dir());
    if let Ok(mut reg) = REGISTRY.write() {
        reg.themes = themes;
        reg.errors = errors;
    }
}

pub fn get(id: &str) -> Option<Theme> {
    let reg = REGISTRY.read().ok()?;
    reg.themes
        .iter()
        .find(|t| t.id.eq_ignore_ascii_case(id))
        .map(|t| t.theme)
}

pub fn display_name(id: &str) -> Option<String> {
    let reg = REGISTRY.read().ok()?;
    reg.themes
        .iter()
        .find(|t| t.id.eq_ignore_ascii_case(id))
        .map(|t| t.name.clone())
}

/// `(id, display name)` of every loaded custom theme, sorted by file name.
pub fn list() -> Vec<(String, String)> {
    REGISTRY
        .read()
        .map(|reg| {
            reg.themes
                .iter()
                .map(|t| (t.id.clone(), t.name.clone()))
                .collect()
        })
        .unwrap_or_default()
}

pub fn errors() -> Vec<String> {
    REGISTRY
        .read()
        .map(|reg| reg.errors.clone())
        .unwrap_or_default()
}

fn load_dir(dir: &Path) -> (Vec<CustomTheme>, Vec<String>) {
    let mut themes = Vec::new();
    let mut errors = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (themes, errors); // no themes/ folder is the normal case
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    paths.sort();

    for path in paths {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase());
        let is_toml = ext.as_deref() == Some("toml");
        let is_yaml = matches!(ext.as_deref(), Some("yaml" | "yml"));
        if !is_toml && !is_yaml {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let file = path
            .file_name()
            .map(|f| f.to_string_lossy().into_owned())
            .unwrap_or_default();

        if ThemeMode::from(stem.to_string()) != ThemeMode::Custom(stem.to_string()) {
            errors.push(format!(
                "{file}: name clashes with a built-in theme, rename the file"
            ));
            continue;
        }
        if themes
            .iter()
            .any(|t: &CustomTheme| t.id.eq_ignore_ascii_case(stem))
        {
            errors.push(format!("{file}: duplicate theme name '{stem}'"));
            continue;
        }

        let parsed = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|text| {
                if is_toml {
                    parse_toml(&text)
                } else {
                    parse_base16(&text)
                }
            });
        match parsed {
            Ok((name, seed)) => themes.push(CustomTheme {
                id: stem.to_string(),
                name: name.unwrap_or_else(|| stem.to_string()),
                theme: seeded(seed),
            }),
            Err(e) => errors.push(format!("{file}: {e}")),
        }
    }
    (themes, errors)
}

fn parse_hex(s: &str) -> Result<Color32, String> {
    let h = s.trim().trim_start_matches('#');
    if h.len() != 6 || !h.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(format!("'{s}' is not a #RRGGBB color"));
    }
    let v = u32::from_str_radix(h, 16).map_err(|e| e.to_string())?;
    Ok(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}

// ---------------------------------------------------------------------------
// Native TOML format
// ---------------------------------------------------------------------------

pub const SEED_KEYS: [&str; 17] = [
    "bg",
    "surface",
    "popup",
    "control",
    "border",
    "fg",
    "fg_strong",
    "fg_muted",
    "accent",
    "header_bg",
    "header_bg_hover",
    "header_fg",
    "hover",
    "selection",
    "ok",
    "warn",
    "err",
];

fn seed_slot<'a>(seed: &'a mut Seed, key: &str) -> Option<&'a mut Color32> {
    Some(match key {
        "bg" => &mut seed.bg,
        "surface" => &mut seed.surface,
        "popup" => &mut seed.popup,
        "control" => &mut seed.control,
        "border" => &mut seed.border,
        "fg" => &mut seed.fg,
        "fg_strong" => &mut seed.fg_strong,
        "fg_muted" => &mut seed.fg_muted,
        "accent" => &mut seed.accent,
        "header_bg" => &mut seed.header_bg,
        "header_bg_hover" => &mut seed.header_bg_hover,
        "header_fg" => &mut seed.header_fg,
        "hover" => &mut seed.hover,
        "selection" => &mut seed.selection,
        "ok" => &mut seed.ok,
        "warn" => &mut seed.warn,
        "err" => &mut seed.err,
        _ => return None,
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ThemeFile {
    name: Option<String>,
    extends: Option<String>,
    dark: Option<bool>,
    #[serde(default)]
    colors: BTreeMap<String, String>,
}

pub(super) fn parse_toml(text: &str) -> Result<(Option<String>, Seed), String> {
    let f: ThemeFile = toml::from_str(text).map_err(|e| e.message().to_string())?;
    let base_id = match (&f.extends, f.dark) {
        (Some(id), _) => id.as_str(),
        (None, Some(false)) => "light-modern",
        (None, _) => "dark-modern",
    };
    let mut seed = builtin_seed(base_id).ok_or_else(|| {
        format!("extends = \"{base_id}\": not a theme that can be extended (classic and custom themes cannot)")
    })?;
    if let Some(dark) = f.dark {
        seed.is_dark = dark;
    }
    for (key, value) in &f.colors {
        let color = parse_hex(value).map_err(|e| format!("colors.{key}: {e}"))?;
        let slot = seed_slot(&mut seed, key).ok_or_else(|| {
            format!(
                "colors.{key}: unknown key, expected one of: {}",
                SEED_KEYS.join(", ")
            )
        })?;
        *slot = color;
    }
    // A recolored header would otherwise keep the base theme's hover shade.
    if f.colors.contains_key("header_bg") && !f.colors.contains_key("header_bg_hover") {
        seed.header_bg_hover = seed.header_bg.lerp_to_gamma(seed.header_fg, 0.18);
    }
    Ok((f.name, seed))
}

// ---------------------------------------------------------------------------
// base16 / base24 YAML
// ---------------------------------------------------------------------------

/// Minimal line-based reader: only `key: value` pairs are needed, nesting is ignored,
/// so both the flat (`base00: "..."`) and the `palette:` layouts work without a YAML crate.
pub(super) fn parse_base16(text: &str) -> Result<(Option<String>, Seed), String> {
    let mut name = None;
    let mut variant = None;
    let mut base: [Option<Color32>; 24] = [None; 24];

    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, raw)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim().trim_matches('"');
        let raw = raw.trim();
        let value = match raw.chars().next() {
            Some(q @ ('"' | '\'')) => raw[1..].split(q).next().unwrap_or(""),
            _ => raw.split_whitespace().next().unwrap_or(""),
        };
        match key {
            "scheme" | "name" if !value.is_empty() => name = Some(value.to_string()),
            "variant" => variant = Some(value.to_ascii_lowercase()),
            k if k.len() == 6 && k.starts_with("base") => {
                if let Ok(idx) = usize::from_str_radix(&k[4..], 16) {
                    if idx < 24 {
                        base[idx] = Some(parse_hex(value).map_err(|e| format!("{k}: {e}"))?);
                    }
                }
            }
            _ => {}
        }
    }

    let mut b = [Color32::BLACK; 16];
    for (i, slot) in b.iter_mut().enumerate() {
        *slot = base[i].ok_or_else(|| format!("base{i:02X} is missing, not a base16 scheme"))?;
    }
    let is_dark = match variant.as_deref() {
        Some("light") => false,
        Some("dark") => true,
        _ => super::luminance(b[0x00]) < 0.5,
    };

    let header_bg = b[0x0D];
    let header_fg = [b[0x00], b[0x07], b[0x06], b[0x05], Color32::WHITE]
        .into_iter()
        .max_by(|x, y| contrast(*x, header_bg).total_cmp(&contrast(*y, header_bg)))
        .unwrap_or(Color32::WHITE);

    let seed = Seed {
        is_dark,
        bg: b[0x00],
        // base24 base10 is a darker background; base16 has none.
        surface: base[0x10].unwrap_or(b[0x00]),
        popup: b[0x01],
        control: b[0x01],
        border: b[0x03],
        fg: b[0x05],
        fg_strong: b[0x06],
        fg_muted: b[0x04],
        accent: b[0x0D],
        header_bg,
        header_bg_hover: header_bg.lerp_to_gamma(header_fg, 0.18),
        header_fg,
        hover: b[0x01],
        selection: b[0x02],
        ok: b[0x0B],
        warn: b[0x0A],
        err: b[0x08],
    };
    Ok((name, seed))
}

#[cfg(test)]
mod tests {
    use super::*;

    const NORD_FLAT: &str = r#"
scheme: "Nord"
author: "arcticicestudio"
base00: "2E3440"
base01: "3B4252"
base02: "434C5E"
base03: "4C566A"
base04: "D8DEE9"
base05: "E5E9F0"
base06: "ECEFF4"
base07: "8FBCBB"
base08: "BF616A"
base09: "D08770"
base0A: "EBCB8B"
base0B: "A3BE8C"
base0C: "88C0D0"
base0D: "81A1C1"
base0E: "B48EAD"
base0F: "5E81AC"
"#;

    #[test]
    fn base16_flat_and_palette_layouts_parse_the_same() {
        let palette = NORD_FLAT
            .replace(
                "scheme: \"Nord\"",
                "system: \"base16\"\nname: \"Nord\"\nvariant: \"dark\"\npalette:",
            )
            .replace("\nbase", "\n  base")
            .replace('"', "'")
            .replace("'2E", "'#2E");
        let (n1, s1) = parse_base16(NORD_FLAT).unwrap();
        let (n2, s2) = parse_base16(&palette).unwrap();
        assert_eq!(n1.as_deref(), Some("Nord"));
        assert_eq!(n2.as_deref(), Some("Nord"));
        assert_eq!(seeded(s1), seeded(s2));
        assert!(s1.is_dark);
        assert_eq!(s1.bg, Color32::from_rgb(0x2E, 0x34, 0x40));
        // Auto-picked header text must be readable on the header.
        assert!(contrast(s1.header_fg, s1.header_bg) >= 4.5);
    }

    #[test]
    fn base16_missing_color_is_an_error() {
        let broken = NORD_FLAT.replace("base0F: \"5E81AC\"\n", "");
        assert!(parse_base16(&broken).unwrap_err().contains("base0F"));
    }

    #[test]
    fn toml_extends_overrides_and_rejects_unknown_keys() {
        let (name, seed) = parse_toml(
            "name = \"Nord Aurora\"\nextends = \"nord\"\n[colors]\nheader_bg = \"#B48EAD\"\n",
        )
        .unwrap();
        assert_eq!(name.as_deref(), Some("Nord Aurora"));
        assert_eq!(seed.header_bg, Color32::from_rgb(0xB4, 0x8E, 0xAD));
        assert_eq!(seed.bg, super::super::NORD_SEED.bg);
        assert_ne!(
            seed.header_bg_hover,
            super::super::NORD_SEED.header_bg_hover
        );

        assert!(parse_toml("[colors]\nbackground = \"#000000\"\n")
            .unwrap_err()
            .contains("unknown key"));
        assert!(parse_toml("extends = \"dark\"\n").is_err());
        let (_, light) = parse_toml("dark = false\n").unwrap();
        assert!(!light.is_dark);
    }
}
