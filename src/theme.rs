//! Color themes. Every surface of the app (egui widget, Win32 tooltip and popup menu,
//! egui dialogs) takes its colors from one `Theme`, so a theme is switched in one place.
//!
//! Classic Dark/Light reproduce the original Windows Sidebar gadget look exactly.
//! The VS Code-inspired themes and Nord are derived from a compact `Seed` palette.

pub mod custom;

use crate::i18n::Strings;
use eframe::egui::{self, Color32, Stroke};
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// Theme selected in the config. Serialized as a plain string id: built-in ids
/// (`"nord"`, `"dark-modern"`, ...) or the file stem of a custom theme in `themes/`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
pub enum ThemeMode {
    #[default]
    System,
    Dark,
    Light,
    DarkModern,
    LightModern,
    DarkPlus,
    LightPlus,
    Monokai,
    SolarizedDark,
    SolarizedLight,
    TomorrowNightBlue,
    HighContrast,
    Nord,
    Custom(String),
}

impl ThemeMode {
    /// System and the two classic themes.
    pub const BUILT_IN: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Dark, ThemeMode::Light];
    /// Named built-in themes.
    pub const NAMED: [ThemeMode; 10] = [
        ThemeMode::DarkModern,
        ThemeMode::LightModern,
        ThemeMode::DarkPlus,
        ThemeMode::LightPlus,
        ThemeMode::Monokai,
        ThemeMode::SolarizedDark,
        ThemeMode::SolarizedLight,
        ThemeMode::TomorrowNightBlue,
        ThemeMode::HighContrast,
        ThemeMode::Nord,
    ];

    pub fn id(&self) -> &str {
        match self {
            ThemeMode::System => "system",
            ThemeMode::Dark => "dark",
            ThemeMode::Light => "light",
            ThemeMode::DarkModern => "dark-modern",
            ThemeMode::LightModern => "light-modern",
            ThemeMode::DarkPlus => "dark-plus",
            ThemeMode::LightPlus => "light-plus",
            ThemeMode::Monokai => "monokai",
            ThemeMode::SolarizedDark => "solarized-dark",
            ThemeMode::SolarizedLight => "solarized-light",
            ThemeMode::TomorrowNightBlue => "tomorrow-night-blue",
            ThemeMode::HighContrast => "high-contrast",
            ThemeMode::Nord => "nord",
            ThemeMode::Custom(id) => id,
        }
    }

    fn builtin_from_id(id: &str) -> Option<ThemeMode> {
        Self::BUILT_IN
            .into_iter()
            .chain(Self::NAMED)
            .find(|t| t.id().eq_ignore_ascii_case(id))
    }

    /// Colors to draw with. An unknown custom theme falls back to System.
    pub fn resolve(&self) -> Theme {
        match self {
            ThemeMode::System => {
                if crate::platform::is_system_dark_theme() {
                    CLASSIC_DARK
                } else {
                    CLASSIC_LIGHT
                }
            }
            ThemeMode::Dark => CLASSIC_DARK,
            ThemeMode::Light => CLASSIC_LIGHT,
            ThemeMode::DarkModern => *DARK_MODERN,
            ThemeMode::LightModern => *LIGHT_MODERN,
            ThemeMode::DarkPlus => *DARK_PLUS,
            ThemeMode::LightPlus => *LIGHT_PLUS,
            ThemeMode::Monokai => *MONOKAI,
            ThemeMode::SolarizedDark => *SOLARIZED_DARK,
            ThemeMode::SolarizedLight => *SOLARIZED_LIGHT,
            ThemeMode::TomorrowNightBlue => *TOMORROW_NIGHT_BLUE,
            ThemeMode::HighContrast => *HIGH_CONTRAST,
            ThemeMode::Nord => *NORD,
            ThemeMode::Custom(id) => custom::get(id).unwrap_or_else(|| ThemeMode::System.resolve()),
        }
    }

    /// Theme names are proper nouns; only System and the classic ones are localized.
    pub fn display_name(&self, s: &Strings) -> String {
        match self {
            ThemeMode::System => s.theme_system.into(),
            ThemeMode::Dark => s.theme_dark.into(),
            ThemeMode::Light => s.theme_light.into(),
            ThemeMode::DarkModern => "Dark Modern".into(),
            ThemeMode::LightModern => "Light Modern".into(),
            ThemeMode::DarkPlus => "Dark+".into(),
            ThemeMode::LightPlus => "Light+".into(),
            ThemeMode::Monokai => "Monokai".into(),
            ThemeMode::SolarizedDark => "Solarized Dark".into(),
            ThemeMode::SolarizedLight => "Solarized Light".into(),
            ThemeMode::TomorrowNightBlue => "Tomorrow Night Blue".into(),
            ThemeMode::HighContrast => "High Contrast".into(),
            ThemeMode::Nord => "Nord".into(),
            ThemeMode::Custom(id) => custom::display_name(id).unwrap_or_else(|| id.clone()),
        }
    }
}

impl From<String> for ThemeMode {
    fn from(id: String) -> Self {
        ThemeMode::builtin_from_id(&id).unwrap_or(ThemeMode::Custom(id))
    }
}

impl From<ThemeMode> for String {
    fn from(t: ThemeMode) -> Self {
        t.id().to_string()
    }
}

/// Colors of the main gadget window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WidgetColors {
    pub bg: Color32,
    pub border: Color32,
    pub title: Color32,
    pub section_bg: Color32,
    pub section_drag_bg: Color32,
    pub section_text: Color32,
    pub host_text: Color32,
    pub row_hover: Color32,
    pub row_drag: Color32,
    pub grip: Color32,
    pub icon_idle: Color32,
    pub icon_hover: Color32,
    pub latency: Color32,
    pub latency_high: Color32,
    pub close_hover: Color32,
}

/// Colors of the native (GDI-drawn) tooltip and context menu.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PopupColors {
    pub bg: Color32,
    pub border: Color32,
    pub text: Color32,
    pub title: Color32,
    pub secondary: Color32,
    pub muted: Color32,
    pub uptime: Color32,
    pub separator: Color32,
    pub hover: Color32,
    pub accent: Color32,
    pub arrow: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub crit: Color32,
    pub pending: Color32,
    pub reason_optional: Color32,
    pub reason_critical: Color32,
}

/// Colors of the settings window chrome (panels, section cards, primary button).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DialogColors {
    pub panel_bg: Color32,
    pub footer_bg: Color32,
    pub footer_border: Color32,
    pub card_fill: Color32,
    pub card_stroke: Color32,
    pub card_title: Color32,
    pub primary_btn: Color32,
    pub primary_btn_text: Color32,
}

/// Overrides for stock egui controls. Classic themes keep stock egui visuals (`None`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlColors {
    pub surface: Color32,
    pub popup: Color32,
    pub field: Color32,
    pub control: Color32,
    pub border: Color32,
    pub text: Color32,
    pub text_strong: Color32,
    pub accent: Color32,
    pub hover: Color32,
    pub selection: Color32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    pub is_dark: bool,
    pub widget: WidgetColors,
    pub popup: PopupColors,
    pub dialog: DialogColors,
    pub controls: Option<ControlColors>,
}

impl Theme {
    /// egui visuals for dialog viewports (settings, host/group editors).
    pub fn egui_visuals(&self) -> egui::Visuals {
        let mut v = if self.is_dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        let Some(c) = self.controls else {
            return v;
        };
        // Hover tint is mixed toward the text color so it is visible on any base.
        let control_hover = c.control.lerp_to_gamma(c.text, 0.12);

        v.panel_fill = c.surface;
        v.window_fill = c.popup;
        v.window_stroke = Stroke::new(1.0, c.border);
        v.extreme_bg_color = c.field;
        // Text fields use the control color so they stand out even when bg == surface.
        v.text_edit_bg_color = Some(c.control);
        v.faint_bg_color = c.hover;
        v.code_bg_color = c.control;
        v.hyperlink_color = c.accent;
        v.selection.bg_fill = c.selection;
        v.selection.stroke = Stroke::new(1.0, c.text_strong);

        let w = &mut v.widgets;
        w.noninteractive.bg_fill = c.surface;
        w.noninteractive.weak_bg_fill = c.surface;
        w.noninteractive.bg_stroke = Stroke::new(1.0, c.border);
        w.noninteractive.fg_stroke = Stroke::new(1.0, c.text);

        w.inactive.bg_fill = c.control;
        w.inactive.weak_bg_fill = c.control;
        w.inactive.fg_stroke = Stroke::new(1.0, c.text);
        w.inactive.bg_stroke = Stroke::new(1.0, c.border);

        w.hovered.bg_fill = control_hover;
        w.hovered.weak_bg_fill = control_hover;
        w.hovered.bg_stroke = Stroke::new(1.0, c.accent);
        w.hovered.fg_stroke = Stroke::new(1.5, c.text_strong);

        w.active.bg_fill = c.selection;
        w.active.weak_bg_fill = c.selection;
        w.active.bg_stroke = Stroke::new(1.0, c.accent);
        w.active.fg_stroke = Stroke::new(2.0, c.text_strong);

        w.open.bg_fill = c.control;
        w.open.weak_bg_fill = c.control;
        w.open.bg_stroke = Stroke::new(1.0, c.border);
        w.open.fg_stroke = Stroke::new(1.0, c.text_strong);
        v
    }
}

/// Makes the native title bar of a dialog viewport dark or light to match the theme.
/// Re-sent for the first frames of each window (a reopened dialog is a new window, and a
/// command sent before the native window exists is dropped) and on change.
pub fn sync_title_bar(ctx: &egui::Context, theme: &Theme) {
    let want = if theme.is_dark {
        egui::SystemTheme::Dark
    } else {
        egui::SystemTheme::Light
    };
    let id = egui::Id::unique(("netmon_title_bar_theme", ctx.viewport_id()));
    let sent = ctx.data(|d| d.get_temp::<egui::SystemTheme>(id));
    if sent != Some(want) || ctx.cumulative_frame_nr() < 10 {
        ctx.send_viewport_cmd(egui::ViewportCommand::SetTheme(want));
        ctx.data_mut(|d| d.insert_temp(id, want));
    }
}

/// Win32 COLORREF (0x00BBGGRR).
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const fn colorref(c: Color32) -> u32 {
    (c.r() as u32) | ((c.g() as u32) << 8) | ((c.b() as u32) << 16)
}

/// WCAG 2.x relative luminance of an opaque sRGB color.
pub fn luminance(c: Color32) -> f32 {
    fn lin(v: u8) -> f32 {
        let v = v as f32 / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    }
    0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
}

/// WCAG contrast ratio, 1.0..=21.0.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

// ---------------------------------------------------------------------------
// Classic themes: original hand-tuned colors, kept as-is.
// ---------------------------------------------------------------------------

pub const CLASSIC_DARK: Theme = Theme {
    is_dark: true,
    widget: WidgetColors {
        bg: rgb(0x303030),
        border: rgb(0xAAAAAA),
        title: rgb(0x7AC5FF),
        section_bg: rgb(0x003399),
        section_drag_bg: rgb(0x1658C8),
        section_text: Color32::WHITE,
        host_text: rgb(0xE4E4E4),
        row_hover: rgb(0x3C3C3C),
        row_drag: rgb(0x465264),
        grip: rgb(0x757575),
        icon_idle: rgb(0x5282C8),
        icon_hover: rgb(0x9EC5FF),
        latency: rgb(0x9AA2AE),
        latency_high: rgb(0xFFCA18),
        close_hover: rgb(0xFF6B6B),
    },
    popup: PopupColors {
        bg: rgb(0x262628),
        border: rgb(0x6E7682),
        text: rgb(0xE8ECF0),
        title: rgb(0xFFFFFF),
        secondary: rgb(0xB8C2CE),
        muted: rgb(0x8D97A5),
        uptime: rgb(0xA8B8CA),
        separator: rgb(0x454B56),
        hover: rgb(0x3A414F),
        accent: rgb(0x7AC5FF),
        arrow: rgb(0xC8D2DE),
        ok: rgb(0x4EE058),
        warn: rgb(0xFFD228),
        crit: rgb(0xFF5A5A),
        pending: rgb(0xAAB2BD),
        reason_optional: rgb(0xE8CA72),
        reason_critical: rgb(0xFF9494),
    },
    dialog: DialogColors {
        panel_bg: rgb(0x1E2025),
        footer_bg: rgb(0x23252B),
        footer_border: rgb(0x363942),
        card_fill: rgb(0x27292F),
        card_stroke: rgb(0x393C45),
        card_title: rgb(0x9EB4D8),
        primary_btn: rgb(0x2B6CDF),
        primary_btn_text: Color32::WHITE,
    },
    controls: None,
};

pub const CLASSIC_LIGHT: Theme = Theme {
    is_dark: false,
    widget: WidgetColors {
        bg: rgb(0xF3F5F8),
        border: rgb(0xA4AEBC),
        title: rgb(0x0F52A8),
        section_bg: rgb(0x1E5BB8),
        section_drag_bg: rgb(0x3474D4),
        section_text: Color32::WHITE,
        host_text: rgb(0x1C2229),
        row_hover: rgb(0xE2E8F0),
        row_drag: rgb(0xCCD8E8),
        grip: rgb(0x8D96A3),
        icon_idle: rgb(0x2B68C4),
        icon_hover: rgb(0x0F52A8),
        latency: rgb(0x646D7A),
        // Bright yellow/red from the dark theme are unreadable on the light body.
        latency_high: rgb(0xB45309),
        close_hover: rgb(0xDC2626),
    },
    popup: PopupColors {
        bg: rgb(0xFAFBFD),
        border: rgb(0xB0BAC6),
        text: rgb(0x1B2028),
        title: rgb(0x161B22),
        secondary: rgb(0x475569),
        muted: rgb(0x526071),
        uptime: rgb(0x3B4A5E),
        separator: rgb(0xD2D8E2),
        hover: rgb(0xDCE7F5),
        accent: rgb(0x0F52A8),
        arrow: rgb(0x3A424E),
        ok: rgb(0x15803D),
        warn: rgb(0xB45309),
        crit: rgb(0xDC2626),
        pending: rgb(0x64748B),
        reason_optional: rgb(0xB45309),
        reason_critical: rgb(0xDC2626),
    },
    dialog: DialogColors {
        panel_bg: rgb(0xECEEF3),
        footer_bg: rgb(0xE4E7EE),
        footer_border: rgb(0xD2D7E1),
        card_fill: rgb(0xF6F7FA),
        card_stroke: rgb(0xDCE1EA),
        card_title: rgb(0x365B99),
        primary_btn: rgb(0x2B6CDF),
        primary_btn_text: Color32::WHITE,
    },
    controls: None,
};

// ---------------------------------------------------------------------------
// Seed-derived themes.
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy)]
pub(crate) struct Seed {
    pub(crate) is_dark: bool,
    /// Gadget body, section cards, text fields.
    pub(crate) bg: Color32,
    /// Dialog panels (VS Code side bar).
    pub(crate) surface: Color32,
    /// Tooltip, context menu, combo popups.
    pub(crate) popup: Color32,
    /// Buttons, combo boxes, slider rails.
    pub(crate) control: Color32,
    pub(crate) border: Color32,
    pub(crate) fg: Color32,
    pub(crate) fg_strong: Color32,
    pub(crate) fg_muted: Color32,
    pub(crate) accent: Color32,
    pub(crate) header_bg: Color32,
    pub(crate) header_bg_hover: Color32,
    pub(crate) header_fg: Color32,
    pub(crate) hover: Color32,
    pub(crate) selection: Color32,
    pub(crate) ok: Color32,
    pub(crate) warn: Color32,
    pub(crate) err: Color32,
}

/// WCAG AA minimum for body text.
const MIN_TEXT: f32 = 4.5;
/// WCAG minimum for icons and other non-text UI, also used for short header labels.
const MIN_UI: f32 = 3.0;

/// Moves `fg` toward white or black (whichever the backgrounds call for) until it reaches
/// `min` contrast against every background. Colors that already pass are kept as-is.
fn readable(fg: Color32, bgs: &[Color32], min: f32) -> Color32 {
    let worst = |c: Color32| bgs.iter().map(|b| contrast(c, *b)).fold(f32::MAX, f32::min);
    if worst(fg) >= min {
        return fg;
    }
    let avg = bgs.iter().map(|b| luminance(*b)).sum::<f32>() / bgs.len() as f32;
    // ~0.18 is where white and black give equal contrast.
    let target = if avg < 0.18 {
        Color32::WHITE
    } else {
        Color32::BLACK
    };
    (1..=20)
        .map(|i| fg.lerp_to_gamma(target, i as f32 / 20.0))
        .find(|c| worst(*c) >= min)
        .unwrap_or(target)
}

/// Keeps palette colors where they are readable and nudges the rest (Solarized and Nord
/// are low-contrast by design) so text in the widget, tooltip and dialogs stays legible.
fn legible(mut s: Seed) -> Seed {
    let text_bgs = [s.bg, s.surface, s.popup, s.control, s.hover, s.selection];
    s.fg = readable(s.fg, &text_bgs, MIN_TEXT);
    s.fg_strong = readable(s.fg_strong, &text_bgs, MIN_TEXT);
    s.fg_muted = readable(s.fg_muted, &[s.bg, s.popup], MIN_TEXT);
    s.fg_muted = readable(s.fg_muted, &[s.selection], MIN_UI);
    for c in [&mut s.ok, &mut s.warn, &mut s.err] {
        *c = readable(*c, &[s.bg, s.popup], MIN_TEXT);
    }
    s.accent = readable(s.accent, &[s.bg, s.surface], MIN_TEXT);
    s.accent = readable(s.accent, &[s.popup, s.selection], MIN_UI);
    s.header_fg = readable(s.header_fg, &[s.header_bg], MIN_UI);
    if contrast(s.header_fg, s.header_bg_hover) < MIN_UI {
        let away = if luminance(s.header_fg) > 0.18 {
            Color32::BLACK
        } else {
            Color32::WHITE
        };
        s.header_bg_hover = s.header_bg.lerp_to_gamma(away, 0.2);
    }
    s
}

pub(crate) fn seeded(s: Seed) -> Theme {
    let s = legible(s);
    Theme {
        is_dark: s.is_dark,
        widget: WidgetColors {
            bg: s.bg,
            border: s.border,
            title: s.accent,
            section_bg: s.header_bg,
            section_drag_bg: s.header_bg_hover,
            section_text: s.header_fg,
            host_text: s.fg,
            row_hover: s.hover,
            row_drag: s.selection,
            grip: s.fg_muted,
            icon_idle: s.fg_muted,
            icon_hover: s.accent,
            latency: s.fg_muted,
            latency_high: s.warn,
            close_hover: s.err,
        },
        popup: PopupColors {
            bg: s.popup,
            border: s.border,
            text: s.fg,
            title: s.fg_strong,
            secondary: s.fg,
            muted: s.fg_muted,
            uptime: s.fg_muted,
            separator: s.border,
            hover: s.selection,
            accent: s.accent,
            arrow: s.fg_muted,
            ok: s.ok,
            warn: s.warn,
            crit: s.err,
            pending: s.fg_muted,
            reason_optional: s.warn,
            reason_critical: s.err,
        },
        dialog: DialogColors {
            panel_bg: s.surface,
            footer_bg: s.bg,
            footer_border: s.border,
            card_fill: s.bg,
            card_stroke: s.border,
            card_title: s.accent,
            primary_btn: s.header_bg,
            primary_btn_text: s.header_fg,
        },
        controls: Some(ControlColors {
            surface: s.surface,
            popup: s.popup,
            field: s.bg,
            control: s.control,
            border: s.border,
            text: s.fg,
            text_strong: s.fg_strong,
            accent: s.accent,
            hover: s.hover,
            selection: s.selection,
        }),
    }
}

const DARK_MODERN_SEED: Seed = Seed {
    is_dark: true,
    bg: rgb(0x1F1F1F),
    surface: rgb(0x181818),
    popup: rgb(0x1F1F1F),
    control: rgb(0x313131),
    border: rgb(0x454545),
    fg: rgb(0xCCCCCC),
    fg_strong: rgb(0xFFFFFF),
    fg_muted: rgb(0x9D9D9D),
    accent: rgb(0x4DAAFC),
    header_bg: rgb(0x0078D4),
    header_bg_hover: rgb(0x1F8AD2),
    header_fg: rgb(0xFFFFFF),
    hover: rgb(0x2A2D2E),
    selection: rgb(0x04395E),
    ok: rgb(0x73C991),
    warn: rgb(0xCCA700),
    err: rgb(0xF14C4C),
};
pub static DARK_MODERN: LazyLock<Theme> = LazyLock::new(|| seeded(DARK_MODERN_SEED));

const DARK_PLUS_SEED: Seed = Seed {
    is_dark: true,
    bg: rgb(0x1E1E1E),
    surface: rgb(0x252526),
    popup: rgb(0x252526),
    control: rgb(0x3C3C3C),
    border: rgb(0x454545),
    fg: rgb(0xD4D4D4),
    fg_strong: rgb(0xFFFFFF),
    fg_muted: rgb(0xA0A0A0),
    accent: rgb(0x3794FF),
    header_bg: rgb(0x007ACC),
    header_bg_hover: rgb(0x1C8CD9),
    header_fg: rgb(0xFFFFFF),
    hover: rgb(0x2A2D2E),
    selection: rgb(0x094771),
    ok: rgb(0x73C991),
    warn: rgb(0xCCA700),
    err: rgb(0xF14C4C),
};
pub static DARK_PLUS: LazyLock<Theme> = LazyLock::new(|| seeded(DARK_PLUS_SEED));

const LIGHT_MODERN_SEED: Seed = Seed {
    is_dark: false,
    bg: rgb(0xFFFFFF),
    surface: rgb(0xF8F8F8),
    popup: rgb(0xFFFFFF),
    control: rgb(0xEDEDED),
    border: rgb(0xCECECE),
    fg: rgb(0x3B3B3B),
    fg_strong: rgb(0x1F1F1F),
    fg_muted: rgb(0x767676),
    accent: rgb(0x005FB8),
    header_bg: rgb(0x005FB8),
    header_bg_hover: rgb(0x1A73C8),
    header_fg: rgb(0xFFFFFF),
    hover: rgb(0xF2F2F2),
    selection: rgb(0xE4E6F1),
    ok: rgb(0x388A34),
    warn: rgb(0xBF8803),
    err: rgb(0xE51400),
};
pub static LIGHT_MODERN: LazyLock<Theme> = LazyLock::new(|| seeded(LIGHT_MODERN_SEED));

const LIGHT_PLUS_SEED: Seed = Seed {
    is_dark: false,
    bg: rgb(0xFFFFFF),
    surface: rgb(0xF3F3F3),
    popup: rgb(0xF3F3F3),
    control: rgb(0xE4E4E4),
    border: rgb(0xCECECE),
    fg: rgb(0x000000),
    fg_strong: rgb(0x000000),
    fg_muted: rgb(0x717171),
    accent: rgb(0x006AB1),
    header_bg: rgb(0x007ACC),
    header_bg_hover: rgb(0x1C8CD9),
    header_fg: rgb(0xFFFFFF),
    hover: rgb(0xE8E8E8),
    selection: rgb(0xADD6FF),
    ok: rgb(0x388A34),
    warn: rgb(0xBF8803),
    err: rgb(0xE51400),
};
pub static LIGHT_PLUS: LazyLock<Theme> = LazyLock::new(|| seeded(LIGHT_PLUS_SEED));

const MONOKAI_SEED: Seed = Seed {
    is_dark: true,
    bg: rgb(0x272822),
    surface: rgb(0x1E1F1C),
    popup: rgb(0x1E1F1C),
    control: rgb(0x414339),
    border: rgb(0x75715E),
    fg: rgb(0xF8F8F2),
    fg_strong: rgb(0xF8F8F2),
    fg_muted: rgb(0x90908A),
    accent: rgb(0x66D9EF),
    header_bg: rgb(0x49483E),
    header_bg_hover: rgb(0x5B5A4E),
    header_fg: rgb(0xF8F8F2),
    hover: rgb(0x3E3D32),
    selection: rgb(0x575648),
    ok: rgb(0xA6E22E),
    warn: rgb(0xE6DB74),
    err: rgb(0xF92672),
};
pub static MONOKAI: LazyLock<Theme> = LazyLock::new(|| seeded(MONOKAI_SEED));

const SOLARIZED_DARK_SEED: Seed = Seed {
    is_dark: true,
    bg: rgb(0x002B36),
    surface: rgb(0x00212B),
    popup: rgb(0x00212B),
    control: rgb(0x003847),
    border: rgb(0x586E75),
    fg: rgb(0xB4C0C0),
    fg_strong: rgb(0xEEE8D5),
    fg_muted: rgb(0x657B83),
    accent: rgb(0x268BD2),
    header_bg: rgb(0x005A6F),
    header_bg_hover: rgb(0x047AA6),
    header_fg: rgb(0xFDF6E3),
    hover: rgb(0x073642),
    selection: rgb(0x0B4A5A),
    ok: rgb(0x859900),
    warn: rgb(0xB58900),
    err: rgb(0xDC322F),
};
pub static SOLARIZED_DARK: LazyLock<Theme> = LazyLock::new(|| seeded(SOLARIZED_DARK_SEED));

const SOLARIZED_LIGHT_SEED: Seed = Seed {
    is_dark: false,
    bg: rgb(0xFDF6E3),
    surface: rgb(0xEEE8D5),
    popup: rgb(0xEEE8D5),
    control: rgb(0xDDD6C1),
    border: rgb(0x93A1A1),
    fg: rgb(0x586E75),
    fg_strong: rgb(0x073642),
    fg_muted: rgb(0x839496),
    accent: rgb(0x268BD2),
    header_bg: rgb(0x268BD2),
    header_bg_hover: rgb(0x4C9FDB),
    header_fg: rgb(0xFDF6E3),
    hover: rgb(0xEEE8D5),
    selection: rgb(0xCFE0EE),
    ok: rgb(0x859900),
    warn: rgb(0xB58900),
    err: rgb(0xDC322F),
};
pub static SOLARIZED_LIGHT: LazyLock<Theme> = LazyLock::new(|| seeded(SOLARIZED_LIGHT_SEED));

const TOMORROW_NIGHT_BLUE_SEED: Seed = Seed {
    is_dark: true,
    bg: rgb(0x002451),
    surface: rgb(0x001C40),
    popup: rgb(0x001C40),
    control: rgb(0x001733),
    border: rgb(0x7285B7),
    fg: rgb(0xFFFFFF),
    fg_strong: rgb(0xFFFFFF),
    fg_muted: rgb(0x7285B7),
    accent: rgb(0xBBDAFF),
    header_bg: rgb(0xBBDAFF),
    header_bg_hover: rgb(0xD6E8FF),
    header_fg: rgb(0x002451),
    hover: rgb(0x00346E),
    selection: rgb(0x003F8E),
    ok: rgb(0xD1F1A9),
    warn: rgb(0xFFEEAD),
    err: rgb(0xFF9DA4),
};
pub static TOMORROW_NIGHT_BLUE: LazyLock<Theme> =
    LazyLock::new(|| seeded(TOMORROW_NIGHT_BLUE_SEED));

const HIGH_CONTRAST_SEED: Seed = Seed {
    is_dark: true,
    bg: rgb(0x000000),
    surface: rgb(0x000000),
    popup: rgb(0x000000),
    control: rgb(0x262626),
    border: rgb(0x6FC3DF),
    fg: rgb(0xFFFFFF),
    fg_strong: rgb(0xFFFFFF),
    fg_muted: rgb(0xE0E0E0),
    accent: rgb(0xF38518),
    header_bg: rgb(0x6FC3DF),
    header_bg_hover: rgb(0x9AD6EA),
    header_fg: rgb(0x000000),
    hover: rgb(0x2A2A2A),
    selection: rgb(0x264F78),
    ok: rgb(0x89D185),
    warn: rgb(0xFFD700),
    err: rgb(0xF48771),
};
pub static HIGH_CONTRAST: LazyLock<Theme> = LazyLock::new(|| seeded(HIGH_CONTRAST_SEED));

/// Nord palette: https://www.nordtheme.com/docs/colors-and-palettes
const NORD_SEED: Seed = Seed {
    is_dark: true,
    bg: rgb(0x2E3440),        // nord0
    surface: rgb(0x2E3440),   // nord0
    popup: rgb(0x3B4252),     // nord1
    control: rgb(0x3B4252),   // nord1
    border: rgb(0x4C566A),    // nord3
    fg: rgb(0xD8DEE9),        // nord4
    fg_strong: rgb(0xECEFF4), // nord6
    fg_muted: rgb(0xA5ADBA),
    accent: rgb(0x88C0D0),          // nord8
    header_bg: rgb(0x5E81AC),       // nord10
    header_bg_hover: rgb(0x81A1C1), // nord9
    header_fg: rgb(0xECEFF4),       // nord6
    hover: rgb(0x3B4252),           // nord1
    selection: rgb(0x434C5E),       // nord2
    ok: rgb(0xA3BE8C),              // nord14
    warn: rgb(0xEBCB8B),            // nord13
    err: rgb(0xBF616A),             // nord11
};
pub static NORD: LazyLock<Theme> = LazyLock::new(|| seeded(NORD_SEED));

/// Seed of a seed-derived built-in theme, used by custom themes' `extends`.
pub(crate) fn builtin_seed(id: &str) -> Option<Seed> {
    Some(match ThemeMode::builtin_from_id(id)? {
        ThemeMode::DarkModern => DARK_MODERN_SEED,
        ThemeMode::LightModern => LIGHT_MODERN_SEED,
        ThemeMode::DarkPlus => DARK_PLUS_SEED,
        ThemeMode::LightPlus => LIGHT_PLUS_SEED,
        ThemeMode::Monokai => MONOKAI_SEED,
        ThemeMode::SolarizedDark => SOLARIZED_DARK_SEED,
        ThemeMode::SolarizedLight => SOLARIZED_LIGHT_SEED,
        ThemeMode::TomorrowNightBlue => TOMORROW_NIGHT_BLUE_SEED,
        ThemeMode::HighContrast => HIGH_CONTRAST_SEED,
        ThemeMode::Nord => NORD_SEED,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Text needs 4.5:1 (WCAG AA). Icons, section headers and the brand title need 3:1.
    fn audit(name: &str, t: &Theme) -> Vec<String> {
        const TEXT: f32 = 4.5;
        const UI: f32 = 3.0;
        let w = &t.widget;
        let p = &t.popup;
        let d = &t.dialog;
        let mut pairs: Vec<(&str, Color32, Color32, f32)> = vec![
            ("widget.host_text/bg", w.host_text, w.bg, TEXT),
            ("widget.host_text/row_hover", w.host_text, w.row_hover, TEXT),
            ("widget.host_text/row_drag", w.host_text, w.row_drag, TEXT),
            ("widget.latency/bg", w.latency, w.bg, TEXT),
            ("widget.latency_high/bg", w.latency_high, w.bg, TEXT),
            ("widget.title/bg", w.title, w.bg, UI),
            (
                "widget.section_text/section_bg",
                w.section_text,
                w.section_bg,
                UI,
            ),
            (
                "widget.section_text/section_drag_bg",
                w.section_text,
                w.section_drag_bg,
                UI,
            ),
            ("widget.icon_idle/bg", w.icon_idle, w.bg, UI),
            ("widget.icon_hover/bg", w.icon_hover, w.bg, UI),
            ("widget.close_hover/bg", w.close_hover, w.bg, UI),
            ("popup.text/bg", p.text, p.bg, TEXT),
            ("popup.text/hover", p.text, p.hover, TEXT),
            ("popup.title/bg", p.title, p.bg, TEXT),
            ("popup.secondary/bg", p.secondary, p.bg, TEXT),
            ("popup.muted/bg", p.muted, p.bg, TEXT),
            ("popup.uptime/bg", p.uptime, p.bg, TEXT),
            ("popup.ok/bg", p.ok, p.bg, TEXT),
            ("popup.warn/bg", p.warn, p.bg, TEXT),
            ("popup.crit/bg", p.crit, p.bg, TEXT),
            ("popup.pending/bg", p.pending, p.bg, TEXT),
            ("popup.reason_optional/bg", p.reason_optional, p.bg, TEXT),
            ("popup.reason_critical/bg", p.reason_critical, p.bg, TEXT),
            ("popup.accent/hover", p.accent, p.hover, UI),
            ("popup.arrow/bg", p.arrow, p.bg, UI),
            ("popup.arrow/hover", p.arrow, p.hover, UI),
            (
                "dialog.card_title/card_fill",
                d.card_title,
                d.card_fill,
                TEXT,
            ),
            (
                "dialog.primary_btn_text/primary_btn",
                d.primary_btn_text,
                d.primary_btn,
                UI,
            ),
        ];
        if let Some(c) = &t.controls {
            pairs.extend([
                ("controls.text/surface", c.text, c.surface, TEXT),
                ("controls.text/field(bg)", c.text, c.field, TEXT),
                ("controls.text/control", c.text, c.control, TEXT),
                (
                    "controls.text_strong/selection",
                    c.text_strong,
                    c.selection,
                    TEXT,
                ),
                ("controls.text/popup", c.text, c.popup, TEXT),
                ("controls.accent/surface", c.accent, c.surface, UI),
            ]);
        }
        pairs
            .into_iter()
            .filter_map(|(what, fg, bg, min)| {
                let r = contrast(fg, bg);
                (r < min).then(|| format!("{name:>20} {what:<40} {r:5.2} < {min}"))
            })
            .collect()
    }

    fn all_themes() -> Vec<(String, Theme)> {
        let mut v: Vec<(String, Theme)> = vec![
            ("classic-dark".into(), CLASSIC_DARK),
            ("classic-light".into(), CLASSIC_LIGHT),
        ];
        for m in ThemeMode::NAMED {
            v.push((m.id().to_string(), m.resolve()));
        }
        // Example themes shipped in themes/.
        let (_, gruvbox) =
            custom::parse_base16(include_str!("../themes/gruvbox-dark.yaml")).unwrap();
        let (_, aurora) = custom::parse_toml(include_str!("../themes/nord-aurora.toml")).unwrap();
        v.push(("gruvbox-dark".into(), seeded(gruvbox)));
        v.push(("nord-aurora".into(), seeded(aurora)));
        v
    }

    #[test]
    #[ignore = "diagnostic: cargo test palette_adjustments -- --ignored --nocapture"]
    fn palette_adjustments() {
        let seeds = [
            ("dark-modern", DARK_MODERN_SEED),
            ("light-modern", LIGHT_MODERN_SEED),
            ("dark-plus", DARK_PLUS_SEED),
            ("light-plus", LIGHT_PLUS_SEED),
            ("monokai", MONOKAI_SEED),
            ("solarized-dark", SOLARIZED_DARK_SEED),
            ("solarized-light", SOLARIZED_LIGHT_SEED),
            ("tomorrow-night-blue", TOMORROW_NIGHT_BLUE_SEED),
            ("high-contrast", HIGH_CONTRAST_SEED),
            ("nord", NORD_SEED),
        ];
        let hex = |c: Color32| format!("#{:02X}{:02X}{:02X}", c.r(), c.g(), c.b());
        for (name, s) in seeds {
            let a = legible(s);
            let fields = [
                ("fg", s.fg, a.fg),
                ("fg_strong", s.fg_strong, a.fg_strong),
                ("fg_muted", s.fg_muted, a.fg_muted),
                ("accent", s.accent, a.accent),
                ("header_fg", s.header_fg, a.header_fg),
                ("header_bg_hover", s.header_bg_hover, a.header_bg_hover),
                ("ok", s.ok, a.ok),
                ("warn", s.warn, a.warn),
                ("err", s.err, a.err),
            ];
            for (f, before, after) in fields {
                if before != after {
                    println!("{name:>20} {f:<16} {} -> {}", hex(before), hex(after));
                }
            }
        }
    }

    #[test]
    fn builtin_themes_meet_contrast_minimums() {
        let failures: Vec<String> = all_themes().iter().flat_map(|(n, t)| audit(n, t)).collect();
        assert!(failures.is_empty(), "\n{}\n", failures.join("\n"));
    }
}
