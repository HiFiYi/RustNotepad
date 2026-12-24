//! Shared custom-painted widgets: buttons, chips, text inputs, keycaps.

use eframe::egui::{
    pos2, vec2, Align2, Color32, CornerRadius, CursorIcon, Frame, Id, Key, Margin, Response, Rect, Sense,
    Stroke, StrokeKind, TextEdit, Ui,
};

use crate::icons::{draw_icon, Icon};
use crate::theme::{font_medium, font_regular, font_semibold, Palette};

pub fn text_width(ui: &Ui, text: &str, font: eframe::egui::FontId) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, Color32::WHITE).size().x)
}

fn with_tip(mut response: Response, tip: &str) -> Response {
    if !tip.is_empty() {
        response = response.on_hover_text(tip);
    }
    response
}

fn subtle_hover_bg(pal: &Palette) -> Color32 {
    if pal.dark {
        Color32::from_rgba_premultiplied(0xFF, 0xFF, 0xFF, 14)
    } else {
        Color32::from_rgba_premultiplied(0x10, 0x16, 0x20, 14)
    }
}

fn subtle_press_bg(pal: &Palette) -> Color32 {
    if pal.dark {
        Color32::from_rgba_premultiplied(0xFF, 0xFF, 0xFF, 24)
    } else {
        Color32::from_rgba_premultiplied(0x10, 0x16, 0x20, 24)
    }
}

/// A square-ish icon button used in toolbars, headers and tab bars.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    size: f32,
    icon_size: f32,
    tip: &str,
    active: bool,
    enabled: bool,
    pal: &Palette,
) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(size, size), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    let t = if enabled { ui.ctx().animate_bool_with_time(resp.id, hovered, 0.08) } else { 0.0 };
    let pressed = enabled && resp.is_pointer_button_down_on();
    let painter = ui.painter();
    let bg = if active {
        pal.accent_soft
    } else if pressed {
        subtle_press_bg(pal)
    } else if t > 0.0 {
        blend_alpha(subtle_hover_bg(pal), t)
    } else {
        Color32::TRANSPARENT
    };
    if bg != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::same(7), bg);
    }
    let color = if !enabled {
        pal.faint
    } else if active {
        pal.accent
    } else if t > 0.4 {
        pal.text
    } else {
        pal.muted
    };
    let ir = Rect::from_center_size(rect.center(), vec2(icon_size, icon_size));
    draw_icon(painter, ir, icon, color, 1.55);
    let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
    with_tip(resp, if enabled { tip } else { "" })
}


/// Reduce the opacity (and all premultiplied channels) by a factor in `[0, 1]`.
pub fn fade_rgba(color: Color32, factor: f32) -> Color32 {
    let a = factor.clamp(0.0, 1.0);
    Color32::from_rgba_premultiplied(
        (color.r() as f32 * a).round() as u8,
        (color.g() as f32 * a).round() as u8,
        (color.b() as f32 * a).round() as u8,
        (color.a() as f32 * a).round() as u8,
    )
}

/// Helper: apply an alpha factor to an already-transparent color.
pub fn blend_alpha(color: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let a = (color.a() as f32 * t).round() as u8;
    Color32::from_rgba_premultiplied(
        (color.r() as f32 * t).round() as u8,
        (color.g() as f32 * t).round() as u8,
        (color.b() as f32 * t).round() as u8,
        a,
    )
}

pub fn toolbar_button(ui: &mut Ui, icon: Icon, tip: &str, active: bool, enabled: bool, pal: &Palette) -> Response {
    icon_button(ui, icon, 32.0, 17.0, tip, active, enabled, pal)
}

/// A compact toggle chip with a short text label (e.g. Aa, W, .*).
pub fn chip_button(ui: &mut Ui, id_salt: &str, label: &str, active: bool, tip: &str, enabled: bool, pal: &Palette) -> Response {
    let w = (text_width(ui, label, font_medium(12.0)) + 16.0).max(28.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 28.0), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    let painter = ui.painter();
    if active {
        painter.rect_filled(rect, CornerRadius::same(6), pal.accent_soft);
        painter.rect_stroke(rect, CornerRadius::same(6), Stroke::new(1.0, blend_alpha_rgb(pal.accent, 0.45, pal.editor_bg)), StrokeKind::Inside);
    } else if hovered {
        painter.rect_filled(rect, CornerRadius::same(6), pal.card_hover);
    }
    let color = if !enabled {
        pal.faint
    } else if active {
        pal.accent
    } else {
        pal.muted
    };
    painter.text(rect.center() + vec2(0.0, 0.3), Align2::CENTER_CENTER, label, font_medium(12.0), color);
    let _ = id_salt;
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    with_tip(resp, tip)
}

pub fn blend_alpha_rgb(fg: Color32, alpha: f32, bg: Color32) -> Color32 {
    let a = alpha.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * a).round() as u8;
    Color32::from_rgb(lerp(bg.r(), fg.r()), lerp(bg.g(), fg.g()), lerp(bg.b(), fg.b()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonKind {
    Primary,
    Secondary,
    Ghost,
    Danger,
}

pub fn text_button_sized(ui: &mut Ui, label: &str, width: f32, kind: ButtonKind, enabled: bool, pal: &Palette) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 30.0), if enabled { Sense::click() } else { Sense::hover() });
    paint_text_button(ui.painter(), rect, label, kind, &resp, enabled, pal);
    let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
    with_tip(resp, "")
}

pub fn paint_text_button(
    painter: &eframe::egui::Painter,
    rect: Rect,
    label: &str,
    kind: ButtonKind,
    resp: &Response,
    enabled: bool,
    pal: &Palette,
) {
    let hovered = enabled && resp.hovered();
    let pressed = enabled && resp.is_pointer_button_down_on();
    let (fill, text_color, stroke) = match kind {
        ButtonKind::Primary => {
            let fill = if !enabled {
                blend_alpha_rgb(pal.accent, 0.35, pal.menu_bg)
            } else if pressed {
                pal.logo_end
            } else if hovered {
                pal.accent_hover
            } else {
                pal.accent
            };
            (fill, Color32::from_rgb(0xFF, 0xFF, 0xFF), Stroke::NONE)
        }
        ButtonKind::Secondary => {
            let fill = if !enabled {
                pal.panel_card
            } else if pressed {
                pal.active_line
            } else if hovered {
                pal.card_hover
            } else {
                pal.panel_card
            };
            (fill, if enabled { pal.text } else { pal.faint }, Stroke::new(1.0, pal.border))
        }
        ButtonKind::Ghost => {
            let fill = if pressed {
                subtle_press_bg(pal)
            } else if hovered {
                subtle_hover_bg(pal)
            } else {
                Color32::TRANSPARENT
            };
            (fill, if enabled { pal.muted } else { pal.faint }, Stroke::NONE)
        }
        ButtonKind::Danger => {
            let fill = if hovered { blend_alpha_rgb(pal.danger, 0.14, pal.menu_bg) } else { Color32::TRANSPARENT };
            (fill, if enabled { pal.danger } else { pal.faint }, Stroke::NONE)
        }
    };
    if fill != Color32::TRANSPARENT {
        painter.rect_filled(rect, CornerRadius::same(7), fill);
    }
    if stroke != Stroke::NONE {
        painter.rect_stroke(rect, CornerRadius::same(7), stroke, StrokeKind::Inside);
    }
    let font = if kind == ButtonKind::Primary { font_semibold(12.5) } else { font_medium(12.5) };
    painter.text(rect.center() + vec2(0.0, 0.3), Align2::CENTER_CENTER, label, font, text_color);
}

/// A subtle link-style text button, optionally with a leading icon.
pub fn link_button(ui: &mut Ui, icon: Option<Icon>, label: &str, enabled: bool, pal: &Palette) -> Response {
    let font = font_medium(12.0);
    let tw = text_width(ui, label, font.clone());
    let icon_w = if icon.is_some() { 18.0 } else { 0.0 };
    let (rect, resp) = ui.allocate_exact_size(vec2(tw + icon_w + 14.0, 26.0), if enabled { Sense::click() } else { Sense::hover() });
    let hovered = enabled && resp.hovered();
    let painter = ui.painter();
    if hovered {
        painter.rect_filled(rect, CornerRadius::same(6), subtle_hover_bg(pal));
    }
    let color = if !enabled { pal.faint } else if hovered { pal.accent } else { pal.muted };
    let mut tx = rect.left() + 7.0;
    if let Some(ic) = icon {
        let ir = Rect::from_min_size(pos2(tx, rect.center().y - 7.5), vec2(15.0, 15.0));
        draw_icon(painter, ir, ic, if hovered { pal.accent } else { pal.muted }, 1.4);
        tx += icon_w;
    }
    painter.text(pos2(tx, rect.center().y + 0.3), Align2::LEFT_CENTER, label, font, color);
    let resp = if enabled { resp.on_hover_cursor(CursorIcon::PointingHand) } else { resp };
    with_tip(resp, "")
}

pub struct InputResult {
    pub changed: bool,
    pub enter: bool,
    pub shift_enter: bool,
    pub command_enter: bool,
}

/// Rounded single-line input with a focus ring.
pub fn styled_input(
    ui: &mut Ui,
    id: Id,
    value: &mut String,
    hint: &str,
    width: f32,
    height: f32,
    font_size: f32,
    pal: &Palette,
    request_focus: bool,
) -> InputResult {
    let pad_y = ((height - font_size * 1.32) / 2.0).round().clamp(3.0, 12.0) as i8;
    let before = value.clone();
    let frame = Frame::new()
        .fill(pal.input_bg)
        .stroke(Stroke::new(1.0, pal.border))
        .corner_radius(8)
        .inner_margin(Margin::ZERO);
    let mut response_opt: Option<Response> = None;
    let frame_resp = frame.show(ui, |ui| {
        let out = TextEdit::singleline(value)
            .id(id)
            .frame(Frame::NONE)
            .margin(Margin { left: 10, right: 10, top: pad_y, bottom: pad_y })
            .desired_width((width - 2.0).max(24.0))
            .font(font_regular(font_size))
            .text_color(pal.text)
            .hint_text(hint)
            .show(ui);
        let resp = out.response.response.clone();
        if request_focus {
            resp.request_focus();
        }
        response_opt = Some(resp);
        out
    });
    let resp = response_opt.expect("text edit always returns a response");
    let frame_rect = frame_resp.response.rect;
    let ring = request_focus || ui.memory(|m| m.has_focus(id));
    if ring {
        ui.painter().rect_stroke(frame_rect, CornerRadius::same(8), Stroke::new(1.4, pal.accent), StrokeKind::Inside);
    }
    let changed = *value != before;
    let lost = resp.lost_focus();
    let (enter_pressed, modifiers) = ui.input(|i| {
        let enter = i.events.iter().any(|e| matches!(e, eframe::egui::Event::Key { key: Key::Enter, pressed: true, .. }));
        (enter, i.modifiers)
    });
    let enter = lost && enter_pressed;
    InputResult {
        changed,
        enter,
        shift_enter: enter && modifiers.shift,
        command_enter: enter && (modifiers.command || modifiers.ctrl),
    }
}

pub fn draw_keycap(painter: &eframe::egui::Painter, rect: Rect, text: &str, pal: &Palette) {
    painter.rect_filled(rect, CornerRadius::same(5), pal.panel_card);
    painter.rect_stroke(rect, CornerRadius::same(5), Stroke::new(1.0, pal.border), StrokeKind::Inside);
    painter.text(rect.center() + vec2(0.0, 0.4), Align2::CENTER_CENTER, text, font_medium(11.0), pal.muted);
}

/// Draw right-aligned keycaps ending at `right_x`, vertically centered at `cy`. Returns total width.
pub fn draw_keycaps_right(painter: &eframe::egui::Painter, mut right_x: f32, cy: f32, keys: &[&str], pal: &Palette) -> f32 {
    let total_start = right_x;
    for key in keys.iter().rev() {
        let w = key.chars().map(|c| if c.is_ascii() { 6.8 } else { 11.0 }).sum::<f32>() + 13.0;
        right_x -= w;
        let rect = Rect::from_min_size(pos2(right_x, cy - 10.0), vec2(w, 20.0));
        draw_keycap(painter, rect, key, pal);
        right_x -= 4.0;
    }
    total_start - right_x
}

pub fn truncate_with_ellipsis(ui: &Ui, text: &str, font: eframe::egui::FontId, max_width: f32) -> String {
    if text_width(ui, text, font.clone()) <= max_width {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let candidate = format!("{out}{ch}…");
        if text_width(ui, &candidate, font.clone()) > max_width {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        "…".to_owned()
    } else {
        format!("{out}…")
    }
}
