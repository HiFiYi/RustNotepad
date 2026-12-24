//! Visual themes: chrome palette + matching syntect highlighting.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontFamily, FontId, Shadow, Stroke, TextStyle, Theme,
    ThemePreference, Visuals,
};
use syntect::highlighting::{Color as SynColor, Theme as SynTheme, ThemeSet};

const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb(((hex >> 16) & 0xFF) as u8, ((hex >> 8) & 0xFF) as u8, (hex & 0xFF) as u8)
}

/// Premultiplied RGBA color (Color32 stores premultiplied alpha).
const fn rgba(hex: u32, a: u8) -> Color32 {
    const fn pm(c: u8, a: u8) -> u8 { ((c as u16 * a as u16 + 127) / 255) as u8 }
    let r = ((hex >> 16) & 0xFF) as u8;
    let g = ((hex >> 8) & 0xFF) as u8;
    let b = (hex & 0xFF) as u8;
    Color32::from_rgba_premultiplied(pm(r, a), pm(g, a), pm(b, a), a)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ThemeId {
    Ocean,
    Paper,
    SolarizedDark,
    SolarizedLight,
}

impl ThemeId {
    pub const ALL: [ThemeId; 4] = [
        ThemeId::Ocean,
        ThemeId::Paper,
        ThemeId::SolarizedDark,
        ThemeId::SolarizedLight,
    ];

    pub fn id(self) -> &'static str {
        match self {
            ThemeId::Ocean => "ocean",
            ThemeId::Paper => "paper",
            ThemeId::SolarizedDark => "solarized-dark",
            ThemeId::SolarizedLight => "solarized-light",
        }
    }

    pub fn from_id(id: &str) -> Self {
        Self::ALL.into_iter().find(|t| t.id() == id).unwrap_or(ThemeId::Ocean)
    }

    pub fn name(self) -> &'static str {
        match self {
            ThemeId::Ocean => "深海夜幕",
            ThemeId::Paper => "暖纸晨光",
            ThemeId::SolarizedDark => "Solarized Dark",
            ThemeId::SolarizedLight => "Solarized Light",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            ThemeId::Ocean => "RustNotepad Dark",
            ThemeId::Paper => "RustNotepad Light",
            ThemeId::SolarizedDark => "Ethan Schoonover",
            ThemeId::SolarizedLight => "Ethan Schoonover",
        }
    }

    /// The light/dark toggle flips within the same family (Ocean <-> Paper, Solarized D <-> L).
    pub fn toggled(self) -> Self {
        match self {
            ThemeId::Ocean => ThemeId::Paper,
            ThemeId::Paper => ThemeId::Ocean,
            ThemeId::SolarizedDark => ThemeId::SolarizedLight,
            ThemeId::SolarizedLight => ThemeId::SolarizedDark,
        }
    }

    pub fn palette(self) -> Palette {
        match self {
            ThemeId::Ocean => OCEAN,
            ThemeId::Paper => PAPER,
            ThemeId::SolarizedDark => SOLARIZED_DARK,
            ThemeId::SolarizedLight => SOLARIZED_LIGHT,
        }
    }

    pub fn syntect_theme(self, set: &ThemeSet) -> SynTheme {
        let pal = self.palette();
        let base = match self {
            ThemeId::Ocean | ThemeId::SolarizedDark | ThemeId::Paper | ThemeId::SolarizedLight => {
                match self {
                    ThemeId::Ocean => "base16-ocean.dark",
                    ThemeId::Paper => "InspiredGitHub",
                    ThemeId::SolarizedDark => "Solarized (dark)",
                    ThemeId::SolarizedLight => "Solarized (light)",
                }
            }
        };
        let mut theme = set
            .themes
            .get(base)
            .cloned()
            .or_else(|| set.themes.values().next().cloned())
            .unwrap_or_default();
        let bg = pal.editor_bg;
        let fg = pal.syntax_fg;
        theme.settings.background = Some(SynColor { r: bg.r(), g: bg.g(), b: bg.b(), a: 255 });
        theme.settings.foreground = Some(SynColor { r: fg.r(), g: fg.g(), b: fg.b(), a: 255 });
        // Keep selection color in step with the chrome.
        theme.settings.selection = Some(SynColor {
            r: pal.selection.r(),
            g: pal.selection.g(),
            b: pal.selection.b(),
            a: 255,
        });
        theme
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Palette {
    pub dark: bool,
    pub menu_bg: Color32,
    pub toolbar_bg: Color32,
    pub sidebar_bg: Color32,
    pub editor_bg: Color32,
    pub gutter_bg: Color32,
    pub tabbar_bg: Color32,
    pub tab_active_bg: Color32,
    pub tab_hover_bg: Color32,
    pub status_bg: Color32,
    pub panel_card: Color32,
    pub card_hover: Color32,
    pub input_bg: Color32,
    pub border: Color32,
    pub border_soft: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_soft: Color32,
    pub selection: Color32,
    pub active_line: Color32,
    pub find_match: Color32,
    pub find_current: Color32,
    pub danger: Color32,
    pub success: Color32,
    pub warning: Color32,
    pub shadow: Color32,
    pub syntax_fg: Color32,
    pub editor_fg: Color32,
    pub logo_start: Color32,
    pub logo_end: Color32,
    pub overlay: Color32,
}

const OCEAN: Palette = Palette {
    dark: true,
    menu_bg: rgb(0x13171E),
    toolbar_bg: rgb(0x161B23),
    sidebar_bg: rgb(0x12161D),
    editor_bg: rgb(0x1A1F29),
    gutter_bg: rgb(0x161B24),
    tabbar_bg: rgb(0x0E1116),
    tab_active_bg: rgb(0x1A1F29),
    tab_hover_bg: rgb(0x171C25),
    status_bg: rgb(0x11151C),
    panel_card: rgb(0x1B212C),
    card_hover: rgb(0x222A37),
    input_bg: rgb(0x11151C),
    border: rgb(0x2A3342),
    border_soft: rgb(0x222A36),
    text: rgb(0xE8EDF5),
    muted: rgb(0x929DB0),
    faint: rgb(0x5E6A7D),
    accent: rgb(0xFF6B3A),
    accent_hover: rgb(0xFF855E),
    accent_soft: rgba(0xFF6B3A, 36),
    selection: rgba(0x4F7FD6, 120),
    active_line: rgb(0x222938),
    find_match: rgba(0xF2B84B, 78),
    find_current: rgba(0xFF7A45, 128),
    danger: rgb(0xF2777B),
    success: rgb(0x55C7A4),
    warning: rgb(0xE9C46A),
    shadow: rgba(0x000000, 130),
    syntax_fg: rgb(0xD8DEE9),
    editor_fg: rgb(0xD8DEE9),
    logo_start: rgb(0xFF7A45),
    logo_end: rgb(0xE44D1F),
    overlay: rgba(0x05070A, 170),
};

const PAPER: Palette = Palette {
    dark: false,
    menu_bg: rgb(0xF9FAFB),
    toolbar_bg: rgb(0xF3F4F7),
    sidebar_bg: rgb(0xF2F3F6),
    editor_bg: rgb(0xFCFCFA),
    gutter_bg: rgb(0xF6F6F3),
    tabbar_bg: rgb(0xE8EAEE),
    tab_active_bg: rgb(0xFCFCFA),
    tab_hover_bg: rgb(0xF2F3F5),
    status_bg: rgb(0xEDEFF2),
    panel_card: rgb(0xFFFFFF),
    card_hover: rgb(0xF4F6F9),
    input_bg: rgb(0xFFFFFF),
    border: rgb(0xD8DCE3),
    border_soft: rgb(0xE7EAEE),
    text: rgb(0x1E2430),
    muted: rgb(0x657083),
    faint: rgb(0x99A2B2),
    accent: rgb(0xDB5526),
    accent_hover: rgb(0xC2481D),
    accent_soft: rgba(0xDB5526, 24),
    selection: rgba(0x3D86E0, 74),
    active_line: rgb(0xF0F2EE),
    find_match: rgba(0xFFC94A, 130),
    find_current: rgba(0xFF9145, 150),
    danger: rgb(0xC8464B),
    success: rgb(0x1D8A6E),
    warning: rgb(0xB0781E),
    shadow: rgba(0x1A2230, 46),
    syntax_fg: rgb(0x24292F),
    editor_fg: rgb(0x24292F),
    logo_start: rgb(0xF27345),
    logo_end: rgb(0xD94A1E),
    overlay: rgba(0x1A2230, 80),
};

const SOLARIZED_DARK: Palette = Palette {
    dark: true,
    menu_bg: rgb(0x00242D),
    toolbar_bg: rgb(0x073642),
    sidebar_bg: rgb(0x00252F),
    editor_bg: rgb(0x002B36),
    gutter_bg: rgb(0x002630),
    tabbar_bg: rgb(0x001F27),
    tab_active_bg: rgb(0x002B36),
    tab_hover_bg: rgb(0x04323D),
    status_bg: rgb(0x00212A),
    panel_card: rgb(0x073642),
    card_hover: rgb(0x0B404D),
    input_bg: rgb(0x00212A),
    border: rgb(0x0E4A59),
    border_soft: rgb(0x093A46),
    text: rgb(0xEEE8D5),
    muted: rgb(0x93A1A1),
    faint: rgb(0x5F767D),
    accent: rgb(0x2AA198),
    accent_hover: rgb(0x36B8AD),
    accent_soft: rgba(0x2AA198, 38),
    selection: rgba(0x2AA198, 90),
    active_line: rgb(0x073642),
    find_match: rgba(0xB58900, 105),
    find_current: rgba(0xCB4B16, 140),
    danger: rgb(0xDC5B57),
    success: rgb(0x9BB53A),
    warning: rgb(0xD0A52A),
    shadow: rgba(0x000000, 140),
    syntax_fg: rgb(0xCFD6D2),
    editor_fg: rgb(0xEEE8D5),
    logo_start: rgb(0x36B8AD),
    logo_end: rgb(0x23837D),
    overlay: rgba(0x001016, 170),
};

const SOLARIZED_LIGHT: Palette = Palette {
    dark: false,
    menu_bg: rgb(0xFBF5E3),
    toolbar_bg: rgb(0xF0E9D5),
    sidebar_bg: rgb(0xF5EFDC),
    editor_bg: rgb(0xFDF6E3),
    gutter_bg: rgb(0xF6EFDC),
    tabbar_bg: rgb(0xE9E2CD),
    tab_active_bg: rgb(0xFDF6E3),
    tab_hover_bg: rgb(0xF3ECD8),
    status_bg: rgb(0xEEE7D3),
    panel_card: rgb(0xFBF5E3),
    card_hover: rgb(0xF4EDDA),
    input_bg: rgb(0xFFFBEF),
    border: rgb(0xD9D2BD),
    border_soft: rgb(0xE8E1CC),
    text: rgb(0x073642),
    muted: rgb(0x657B83),
    faint: rgb(0x98A4A2),
    accent: rgb(0xCB4B16),
    accent_hover: rgb(0xAA3E12),
    accent_soft: rgba(0xCB4B16, 26),
    selection: rgba(0x268BD2, 66),
    active_line: rgb(0xF3ECd8),
    find_match: rgba(0xE4B93C, 120),
    find_current: rgba(0xE17A3A, 130),
    danger: rgb(0xC0392B),
    success: rgb(0x6C8A1E),
    warning: rgb(0xA67C00),
    shadow: rgba(0x3B3522, 48),
    syntax_fg: rgb(0x4F626A),
    editor_fg: rgb(0x3E5158),
    logo_start: rgb(0xE06A3B),
    logo_end: rgb(0xBF4413),
    overlay: rgba(0x2E2A1C, 80),
};

pub fn font_regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn font_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

pub fn font_semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

pub fn font_mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn font_mono_medium(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("mono_medium".into()))
}

/// Register bundled fonts. CJK and other missing glyphs fall back to the OS font provider.
pub fn install_fonts(ctx: &Context) {
    use egui::FontData;
    let mut fonts = egui::FontDefinitions::default();
    let regular = FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf"));
    let medium = FontData::from_static(include_bytes!("../assets/fonts/Inter-Medium.ttf"));
    let semibold = FontData::from_static(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"));
    let mono_regular = FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"));
    let mono_medium = FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf"));

    fonts.font_data.insert("inter_regular".into(), Arc::new(regular));
    fonts.font_data.insert("inter_medium".into(), Arc::new(medium));
    fonts.font_data.insert("inter_semibold".into(), Arc::new(semibold));
    fonts.font_data.insert("jbmono_regular".into(), Arc::new(mono_regular));
    fonts.font_data.insert("jbmono_medium".into(), Arc::new(mono_medium));

    let prop_fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mono_fallback = fonts
        .families
        .get(&FontFamily::Monospace)
        .cloned()
        .unwrap_or_default();

    fonts.families.insert(
        FontFamily::Proportional,
        [vec!["inter_regular".to_owned()], prop_fallback.clone()].concat(),
    );
    fonts.families.insert(
        FontFamily::Name("medium".into()),
        [vec!["inter_medium".to_owned(), "inter_regular".to_owned()], prop_fallback.clone()].concat(),
    );
    fonts.families.insert(
        FontFamily::Name("semibold".into()),
        [
            vec!["inter_semibold".to_owned(), "inter_medium".to_owned(), "inter_regular".to_owned()],
            prop_fallback.clone(),
        ]
        .concat(),
    );
    fonts.families.insert(
        FontFamily::Monospace,
        [vec!["jbmono_regular".to_owned()], mono_fallback.clone()].concat(),
    );
    fonts.families.insert(
        FontFamily::Name("mono_medium".into()),
        [
            vec!["jbmono_medium".to_owned(), "jbmono_regular".to_owned()],
            mono_fallback.clone(),
        ]
        .concat(),
    );

    ctx.set_fonts(fonts);
}

/// Apply theme colors to egui's own widgets (text selection, scroll bars, inputs, tooltips).
pub fn apply_theme(ctx: &Context, theme: ThemeId, base_font_size: f32) {
    let pal = theme.palette();
    let kind = if pal.dark { Theme::Dark } else { Theme::Light };
    ctx.set_theme(if pal.dark { ThemePreference::Dark } else { ThemePreference::Light });

    let mut style = (*ctx.style_of(kind)).clone();

    style.text_styles.insert(TextStyle::Body, font_regular(base_font_size));
    style.text_styles.insert(TextStyle::Button, font_medium(base_font_size));
    style.text_styles.insert(TextStyle::Small, font_regular(base_font_size - 2.0));
    style.text_styles.insert(TextStyle::Heading, font_semibold(base_font_size + 6.0));
    style.text_styles.insert(TextStyle::Monospace, font_mono(base_font_size));

    let mut v = Visuals::dark();
    if !pal.dark {
        v = Visuals::light();
    }
    v.dark_mode = pal.dark;
    v.override_text_color = Some(pal.text);
    v.panel_fill = pal.editor_bg;
    v.window_fill = pal.menu_bg;
    v.window_stroke = Stroke::new(1.0, pal.border);
    v.window_corner_radius = CornerRadius::same(12);
    v.menu_corner_radius = CornerRadius::same(10);
    v.extreme_bg_color = pal.input_bg;
    v.faint_bg_color = pal.card_hover;
    v.selection.bg_fill = pal.selection;
    v.selection.stroke = Stroke::new(1.0, pal.text);
    v.hyperlink_color = pal.accent;
    v.error_fg_color = pal.danger;
    v.warn_fg_color = pal.warning;
    v.text_cursor.stroke = Stroke::new(1.8, pal.accent);
    v.text_cursor.preview = false;
    v.window_shadow = Shadow { offset: [0, 14], blur: 40, spread: 0, color: pal.shadow };
    v.popup_shadow = Shadow { offset: [0, 10], blur: 28, spread: 0, color: pal.shadow };

    v.widgets.noninteractive.bg_fill = pal.panel_card;
    v.widgets.noninteractive.weak_bg_fill = pal.panel_card;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, pal.border);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(8);

    v.widgets.inactive.bg_fill = pal.input_bg;
    v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, pal.border);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.inactive.corner_radius = CornerRadius::same(7);

    v.widgets.hovered.bg_fill = pal.card_hover;
    v.widgets.hovered.weak_bg_fill = pal.card_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, pal.border);
    v.widgets.hovered.fg_stroke = Stroke::new(1.5, pal.text);
    v.widgets.hovered.corner_radius = CornerRadius::same(7);

    v.widgets.active.bg_fill = pal.accent_soft;
    v.widgets.active.weak_bg_fill = pal.accent_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.0, pal.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.5, pal.text);
    v.widgets.active.corner_radius = CornerRadius::same(7);

    v.widgets.open.bg_fill = pal.card_hover;
    v.widgets.open.weak_bg_fill = pal.card_hover;
    v.widgets.open.bg_stroke = Stroke::new(1.0, pal.border);
    v.widgets.open.fg_stroke = Stroke::new(1.0, pal.text);
    v.widgets.open.corner_radius = CornerRadius::same(7);

    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 5.0);
    style.spacing.interact_size = egui::vec2(28.0, 28.0);
    style.spacing.menu_margin = egui::Margin::same(6);
    style.spacing.window_margin = egui::Margin::same(12);
    style.animation_time = 0.10;
    style.scroll_animation = egui::style::ScrollAnimation::duration(0.10);

    let mut scroll = egui::style::ScrollStyle::thin();
    scroll.floating = true;
    scroll.bar_width = 9.0;
    scroll.floating_width = 6.0;
    scroll.floating_allocated_width = 0.0;
    scroll.handle_min_length = 28.0;
    scroll.dormant_background_opacity = 0.0;
    scroll.active_background_opacity = 0.12;
    scroll.interact_background_opacity = 0.18;
    scroll.dormant_handle_opacity = 0.28;
    scroll.active_handle_opacity = 0.55;
    scroll.interact_handle_opacity = 0.8;
    scroll.foreground_color = true;
    style.spacing.scroll = scroll;

    ctx.set_style_of(kind, style);
}
