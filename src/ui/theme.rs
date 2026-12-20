//! Light and dark palettes: zinc neutrals with a Framework orange accent.

use gpui_kit::component::scroll::ScrollbarMode;
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{font, px, rgb, App, Font, FontWeight, Hsla, SharedString, Window};

use crate::settings::ThemePreference;

/// Named colors for custom-drawn elements. Library components are themed to
/// match by [`apply`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub background: Hsla,
    pub foreground: Hsla,
    /// Secondary text.
    pub muted: Hsla,
    /// Body-adjacent labels, between `foreground` and `muted`.
    pub label: Hsla,
    pub border: Hsla,
    pub card: Hsla,
    /// Input and popover background.
    pub field: Hsla,
    pub field_border: Hsla,
    /// Outline of an unchecked checkbox.
    pub checkbox_border: Hsla,
    /// Background of hovered rows and tabs.
    pub hover: Hsla,
    pub button: Hsla,
    pub button_hover: Hsla,
    /// Filled accent surfaces (primary buttons, selected tab).
    pub accent: Hsla,
    pub accent_hover: Hsla,
    /// Accent-colored text on neutral surfaces.
    pub accent_text: Hsla,
    /// Text on top of `accent`.
    pub on_accent: Hsla,
    /// Accent lines such as the curve and sparklines.
    pub line: Hsla,
    pub point: Hsla,
    pub point_hover: Hsla,
    pub grid: Hsla,
    /// Live telemetry marker on the curve chart.
    pub marker: Hsla,
    /// The decorative gear watermark.
    pub watermark: Hsla,
    pub success: Hsla,
    pub danger: Hsla,
    pub danger_hover: Hsla,
}

fn hex(value: u32) -> Hsla {
    rgb(value).into()
}

impl Palette {
    pub fn light() -> Self {
        Self {
            background: hex(0x00f4_f4f5),
            foreground: hex(0x0018_181b),
            muted: hex(0x0071_717a),
            label: hex(0x0052_525b),
            border: hex(0x00e4_e4e7),
            card: hex(0x00ff_ffff).opacity(0.6),
            field: hex(0x00ff_ffff),
            field_border: hex(0x00d4_d4d8),
            checkbox_border: hex(0x00a1_a1aa),
            hover: hex(0x00e4_e4e7),
            button: hex(0x00e4_e4e7),
            button_hover: hex(0x00d4_d4d8),
            accent: hex(0x00e5_511e),
            accent_hover: hex(0x00f6_6331),
            accent_text: hex(0x00e5_511e),
            on_accent: hex(0x00ff_ffff),
            line: hex(0x00f6_6331),
            point: hex(0x00e5_511e),
            point_hover: hex(0x00f7_814f),
            grid: hex(0x00d4_d4d8),
            marker: hex(0x00f5_9e0b),
            watermark: hex(0x0009_090b).opacity(0.05),
            success: hex(0x0016_a34a),
            danger: hex(0x00dc_2626),
            danger_hover: hex(0x00ef_4444),
        }
    }

    pub fn dark() -> Self {
        Self {
            background: hex(0x0009_090b),
            foreground: hex(0x00f4_f4f5),
            muted: hex(0x00a1_a1aa),
            label: hex(0x00d4_d4d8),
            border: hex(0x0027_272a),
            card: hex(0x0018_181b).opacity(0.6),
            field: hex(0x0018_181b),
            field_border: hex(0x003f_3f46),
            checkbox_border: hex(0x0052_525b),
            hover: hex(0x0027_272a),
            button: hex(0x0027_272a),
            button_hover: hex(0x003f_3f46),
            accent_text: hex(0x00f7_814f),
            line: hex(0x00f7_814f),
            point: hex(0x00f9_a37d),
            grid: hex(0x0027_272a),
            watermark: hex(0x00fa_fafa).opacity(0.05),
            success: hex(0x004a_de80),
            ..Self::light()
        }
    }

    /// The palette for the active theme.
    pub fn of(cx: &App) -> Self {
        if Theme::global(cx).is_dark() {
            Self::dark()
        } else {
            Self::light()
        }
    }
}

/// Applies a theme preference to the whole app. Pass the window when there is
/// one: its appearance is more reliable than the app-wide value on Linux.
pub fn apply(preference: ThemePreference, window: Option<&Window>, cx: &mut App) {
    let mode = match preference {
        ThemePreference::Light => ThemeMode::Light,
        ThemePreference::Dark => ThemeMode::Dark,
        ThemePreference::System => window
            .map_or_else(|| cx.window_appearance(), Window::appearance)
            .into(),
    };
    Theme::change(mode, None, cx);
    let palette = Palette::of(cx);
    let family = ui_font_family(&Theme::global(cx).font_family, cx);
    Theme::update(cx, |theme| {
        theme.font_family = family;
        theme.radius = px(6.);
        theme.scrollbar_mode = ScrollbarMode::Always;
        let colors = &mut theme.colors;
        colors.background = palette.background;
        colors.foreground = palette.foreground;
        colors.muted_foreground = palette.muted;
        colors.border = palette.border;
        colors.input = palette.field_border;
        colors.ring = palette.line;
        colors.caret = palette.foreground;
        colors.popover = palette.field;
        colors.popover_foreground = palette.foreground;
        colors.accent = palette.hover;
        colors.accent_foreground = palette.foreground;
        colors.primary = palette.accent;
        colors.primary_hover = palette.accent_hover;
        colors.primary_active = palette.accent;
        colors.primary_foreground = palette.on_accent;
        colors.button_primary = palette.accent;
        colors.button_primary_hover = palette.accent_hover;
        colors.button_primary_active = palette.accent;
        colors.button_primary_foreground = palette.on_accent;
        colors.secondary = palette.button;
        colors.secondary_hover = palette.button_hover;
        colors.secondary_active = palette.button_hover;
        colors.secondary_foreground = palette.foreground;
        colors.button_secondary = palette.button;
        colors.button_secondary_hover = palette.button_hover;
        colors.button_secondary_active = palette.button_hover;
        colors.button_secondary_foreground = palette.foreground;
        colors.danger = palette.danger;
        colors.danger_hover = palette.danger_hover;
        colors.danger_active = palette.danger;
        colors.danger_foreground = palette.on_accent;
        colors.button_danger = palette.danger;
        colors.button_danger_hover = palette.danger_hover;
        colors.button_danger_active = palette.danger;
        colors.button_danger_foreground = palette.on_accent;
    });
}

/// Common desktop families that ship separate files per weight.
const STATIC_FAMILIES: [&str; 4] = ["Inter", "Noto Sans", "Liberation Sans", "DejaVu Sans"];

/// Returns `current` if it has a distinct semibold, otherwise an installed
/// family that does. On Linux GPUI uses variable fonts at a single weight,
/// which would leave headings looking like body text.
fn ui_font_family(current: &SharedString, cx: &App) -> SharedString {
    let text = cx.text_system();
    let has_semibold = |family: &SharedString| {
        let regular = font(family.clone());
        let semibold = Font {
            weight: FontWeight::SEMIBOLD,
            ..regular.clone()
        };
        text.resolve_font(&regular) != text.resolve_font(&semibold)
    };
    if has_semibold(current) {
        return current.clone();
    }
    let installed = text.all_font_names();
    STATIC_FAMILIES
        .into_iter()
        .filter(|family| installed.iter().any(|name| name == family))
        .map(SharedString::from)
        .find(has_semibold)
        .unwrap_or_else(|| current.clone())
}
