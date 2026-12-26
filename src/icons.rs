//! Hand-drawn vector icons, logo and file-type badges.
//! Everything is painted with egui shapes, so icons stay crisp at any DPI and theme.

use eframe::egui::{
    pos2, vec2, Align2, Color32, CornerRadius, FontFamily, FontId, Painter, Pos2, Rect, Shape, Stroke,
};

use crate::theme::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    NewFile,
    OpenFile,
    OpenFolder,
    Save,
    SaveAll,
    Undo,
    Redo,
    Search,
    Replace,
    FindInFiles,
    Sidebar,
    Wrap,
    Theme,
    Close,
    ChevronRight,
    ChevronDown,
    ArrowUp,
    ArrowDown,
    Folder,
    FolderOpen,
    Plus,
    Check,
    Clock,
    Info,
    Refresh,
    Sparkle,
}

struct Pen<'a> {
    p: &'a Painter,
    r: Rect,
    color: Color32,
    w: f32,
}

impl<'a> Pen<'a> {
    fn pt(&self, x: f32, y: f32) -> Pos2 {
        pos2(self.r.left() + x / 16.0 * self.r.width(), self.r.top() + y / 16.0 * self.r.height())
    }

    fn line(&self, x1: f32, y1: f32, x2: f32, y2: f32) {
        self.p.line_segment([self.pt(x1, y1), self.pt(x2, y2)], Stroke::new(self.w, self.color));
    }

    fn poly(&self, pts: &[(f32, f32)], closed: bool) {
        let mut v: Vec<Pos2> = pts.iter().map(|&(x, y)| self.pt(x, y)).collect();
        if closed {
            if let Some(&first) = v.first() {
                v.push(first);
            }
        }
        self.p.add(Shape::line(v, Stroke::new(self.w, self.color)));
    }

    fn circle(&self, cx: f32, cy: f32, r: f32) {
        self.p.circle_stroke(self.pt(cx, cy), r / 16.0 * self.r.width(), Stroke::new(self.w, self.color));
    }

    fn dot(&self, cx: f32, cy: f32, r: f32) {
        self.p.circle_filled(self.pt(cx, cy), r / 16.0 * self.r.width(), self.color);
    }

    fn rect(&self, x1: f32, y1: f32, x2: f32, y2: f32, radius: f32) {
        let rect = Rect::from_min_max(self.pt(x1, y1), self.pt(x2, y2));
        self.p.rect_stroke(
            rect,
            CornerRadius::same((radius / 16.0 * self.r.width()) as u8),
            Stroke::new(self.w, self.color),
            eframe::egui::StrokeKind::Middle,
        );
    }
}

pub fn draw_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32, width: f32) {
    let pen = Pen { p: painter, r: rect, color, w: width };
    match icon {
        Icon::NewFile => {
            pen.poly(&[(4.0, 1.8), (9.5, 1.8), (12.2, 4.5), (12.2, 14.2), (4.0, 14.2)], true);
            pen.poly(&[(9.5, 1.8), (9.5, 4.5), (12.2, 4.5)], false);
            pen.line(5.9, 9.9, 10.3, 9.9);
            pen.line(8.1, 7.7, 8.1, 12.1);
        }
        Icon::OpenFile => {
            pen.poly(&[(1.8, 4.2), (6.0, 4.2), (7.4, 5.7), (14.2, 5.7), (14.2, 13.2), (1.8, 13.2)], true);
            pen.poly(&[(5.2, 8.2), (10.2, 8.2), (10.2, 12.4)], false);
            pen.poly(&[(7.8, 10.4), (10.2, 12.6), (12.6, 10.4)], false);
        }
        Icon::OpenFolder => {
            pen.poly(&[(1.8, 4.2), (6.0, 4.2), (7.4, 5.7), (14.2, 5.7), (14.2, 13.2), (1.8, 13.2)], true);
            pen.line(8.0, 7.8, 8.0, 11.4);
            pen.line(6.2, 9.6, 9.8, 9.6);
        }
        Icon::Save => {
            pen.poly(&[(2.7, 2.7), (11.5, 2.7), (13.3, 4.5), (13.3, 13.3), (2.7, 13.3)], true);
            pen.poly(&[(5.2, 2.7), (5.2, 6.2), (10.2, 6.2), (10.2, 2.7)], false);
            pen.poly(&[(5.0, 13.3), (5.0, 9.4), (11.0, 9.4), (11.0, 13.3)], false);
        }
        Icon::SaveAll => {
            pen.poly(&[(4.6, 2.6), (10.4, 2.6), (11.5, 3.7), (11.5, 5.0)], false);
            pen.poly(&[(2.6, 5.2), (10.2, 5.2), (13.4, 8.4), (13.4, 13.4), (2.6, 13.4)], true);
            pen.poly(&[(5.0, 5.2), (5.0, 8.0), (9.2, 8.0), (9.2, 5.2)], false);
            pen.poly(&[(5.2, 13.4), (5.2, 10.4), (10.8, 10.4), (10.8, 13.4)], false);
        }
        Icon::Undo => {
            pen.poly(&[(5.4, 3.8), (3.0, 6.2), (5.4, 8.6)], false);
            pen.poly(
                &[(3.0, 6.2), (8.6, 6.2), (11.2, 7.1), (12.5, 9.3), (12.0, 11.5), (9.7, 12.7), (6.4, 12.7)],
                false,
            );
        }
        Icon::Redo => {
            pen.poly(&[(10.6, 3.8), (13.0, 6.2), (10.6, 8.6)], false);
            pen.poly(
                &[(13.0, 6.2), (7.4, 6.2), (4.8, 7.1), (3.5, 9.3), (4.0, 11.5), (6.3, 12.7), (9.6, 12.7)],
                false,
            );
        }
        Icon::Search => {
            pen.circle(7.0, 7.0, 4.2);
            pen.line(10.1, 10.1, 13.5, 13.5);
        }
        Icon::FindInFiles => {
            pen.poly(&[(1.8, 4.4), (5.8, 4.4), (7.2, 5.9), (12.2, 5.9), (12.2, 7.4)], false);
            pen.poly(&[(1.8, 4.4), (1.8, 13.2), (8.7, 13.2)], false);
            pen.circle(10.5, 9.4, 2.5);
            pen.line(12.25, 11.2, 14.1, 13.05);
        }
        Icon::Replace => {
            pen.line(2.8, 5.2, 12.9, 5.2);
            pen.poly(&[(10.5, 3.0), (12.9, 5.2), (10.5, 7.4)], false);
            pen.line(13.2, 10.8, 3.1, 10.8);
            pen.poly(&[(5.5, 8.6), (3.1, 10.8), (5.5, 13.0)], false);
        }
        Icon::Sidebar => {
            pen.rect(1.8, 2.6, 14.2, 13.4, 2.2);
            pen.line(6.2, 2.8, 6.2, 13.2);
            pen.line(3.2, 5.4, 4.8, 5.4);
            pen.line(3.2, 7.6, 4.8, 7.6);
            pen.line(3.2, 9.8, 4.8, 9.8);
        }
        Icon::Wrap => {
            pen.line(2.4, 3.6, 13.6, 3.6);
            pen.line(2.4, 7.2, 11.6, 7.2);
            pen.poly(&[(11.6, 7.2), (13.3, 7.6), (13.9, 9.0), (13.2, 10.3), (11.2, 10.8), (5.2, 10.8)], false);
            pen.poly(&[(7.6, 8.4), (5.2, 10.8), (7.6, 13.2)], false);
            pen.line(2.4, 13.6, 7.8, 13.6);
        }
        Icon::Theme => {
            let center = pen.pt(8.0, 8.0);
            let radius = 5.0 / 16.0 * pen.r.width();
            let mut half = Vec::new();
            for i in 0..=12 {
                let angle = -std::f32::consts::FRAC_PI_2 + std::f32::consts::PI * (i as f32 / 12.0);
                half.push(pos2(center.x + radius * angle.cos(), center.y + radius * angle.sin()));
            }
            painter.add(Shape::convex_polygon(half, color, Stroke::NONE));
            pen.circle(8.0, 8.0, 5.0);
        }
        Icon::Close => {
            pen.line(4.2, 4.2, 11.8, 11.8);
            pen.line(11.8, 4.2, 4.2, 11.8);
        }
        Icon::ChevronRight => pen.poly(&[(6.2, 3.8), (10.4, 8.0), (6.2, 12.2)], false),
        Icon::ChevronDown => pen.poly(&[(3.8, 6.2), (8.0, 10.4), (12.2, 6.2)], false),
        Icon::ArrowUp => {
            pen.line(8.0, 12.8, 8.0, 3.4);
            pen.poly(&[(4.6, 6.8), (8.0, 3.4), (11.4, 6.8)], false);
        }
        Icon::ArrowDown => {
            pen.line(8.0, 3.2, 8.0, 12.6);
            pen.poly(&[(4.6, 9.2), (8.0, 12.6), (11.4, 9.2)], false);
        }
        Icon::Folder | Icon::FolderOpen => {
            let tab = Rect::from_min_max(pen.pt(1.5, 3.3), pen.pt(6.8, 6.6));
            let body_top = if icon == Icon::Folder { 5.0 } else { 5.5 };
            let body = Rect::from_min_max(pen.pt(1.5, body_top), pen.pt(14.5, 13.3));
            painter.rect_filled(tab, CornerRadius::same((0.10 * pen.r.width()) as u8), color);
            painter.rect_filled(body, CornerRadius::same((0.12 * pen.r.width()) as u8), color);
        }
        Icon::Plus => {
            pen.line(8.0, 3.2, 8.0, 12.8);
            pen.line(3.2, 8.0, 12.8, 8.0);
        }
        Icon::Check => pen.poly(&[(3.2, 8.4), (6.6, 11.8), (12.8, 4.6)], false),
        Icon::Clock => {
            pen.circle(8.0, 8.0, 5.6);
            pen.poly(&[(8.0, 4.8), (8.0, 8.2), (10.4, 9.6)], false);
        }
        Icon::Info => {
            pen.circle(8.0, 8.0, 6.0);
            pen.line(8.0, 7.2, 8.0, 11.4);
            pen.dot(8.0, 4.8, 0.85);
        }
        Icon::Refresh => {
            pen.poly(&[(12.6, 6.0), (11.2, 3.9), (8.6, 2.9), (5.8, 3.6), (3.8, 5.8), (3.4, 8.8), (4.8, 11.5), (7.3, 13.0), (10.3, 12.8)], false);
            pen.poly(&[(12.9, 2.6), (12.6, 6.2), (9.2, 5.6)], false);
        }
        Icon::Sparkle => {
            pen.poly(&[(8.0, 1.8), (9.4, 6.6), (14.2, 8.0), (9.4, 9.4), (8.0, 14.2), (6.6, 9.4), (1.8, 8.0), (6.6, 6.6)], true);
        }
    }
}

/// The RustNotepad mark: warm rust tile with a terminal prompt.
pub fn draw_logo(painter: &Painter, rect: Rect, pal: &Palette) {
    let radius = (rect.width() * 0.27).round() as u8;
    painter.rect_filled(
        rect.translate(vec2(0.0, rect.height() * 0.06)),
        CornerRadius::same(radius),
        Color32::from_black_alpha(if pal.dark { 90 } else { 34 }),
    );
    painter.rect_filled(rect, CornerRadius::same(radius), pal.logo_start);
    // subtle bottom shade for depth
    let lower = Rect::from_min_max(pos2(rect.left(), rect.center().y + rect.height() * 0.12), rect.max);
    let shade = Color32::from_rgba_unmultiplied(
        pal.logo_end.r(),
        pal.logo_end.g(),
        pal.logo_end.b(),
        70,
    );
    painter.rect_filled(lower, CornerRadius { nw: 0, ne: 0, sw: radius, se: radius }, shade);

    let w = rect.width();
    let sx = |x: f32| rect.left() + x * w;
    let sy = |y: f32| rect.top() + y * w;
    let stroke_w = (w * 0.082).max(1.4);
    let white = Color32::from_rgb(0xFF, 0xFB, 0xF6);
    painter.add(Shape::line(
        vec![pos2(sx(0.255), sy(0.345)), pos2(sx(0.465), sy(0.515)), pos2(sx(0.255), sy(0.685))],
        Stroke::new(stroke_w, white),
    ));
    painter.line_segment(
        [pos2(sx(0.565), sy(0.685)), pos2(sx(0.765), sy(0.685))],
        Stroke::new(stroke_w, white),
    );
    painter.circle_filled(pos2(sx(0.755), sy(0.285)), (w * 0.048).max(1.2), Color32::from_rgb(0xFF, 0xDE, 0x9E));
}

pub fn language_color(id: &str) -> Color32 {
    let hex: u32 = match id {
        "rust" => 0xFF7A52,
        "python" => 0x4FA3E0,
        "javascript" => 0xF2D44B,
        "typescript" => 0x4C8FE0,
        "json" => 0xF2B441,
        "toml" => 0xB98A6A,
        "yaml" => 0xCB7BDE,
        "markdown" => 0x6FA8FF,
        "c" => 0x7DA6F5,
        "cpp" => 0xF0648C,
        "csharp" => 0x9B7BE8,
        "go" => 0x34C7DC,
        "java" => 0xE88B3A,
        "kotlin" => 0xB48CFF,
        "swift" => 0xFF7B54,
        "html" => 0xF06543,
        "css" => 0x4FA5F0,
        "xml" => 0xE8A55C,
        "shell" => 0x7FD66B,
        "sql" => 0xE9A06A,
        "lua" => 0x5C7CF0,
        "ruby" => 0xF0506E,
        "php" => 0x9AA7E8,
        "perl" => 0x7BB7D8,
        "r" => 0x6BA3F0,
        "scala" => 0xE06A5A,
        "haskell" => 0x9B8CE8,
        "lisp" => 0xB5A26A,
        "batch" => 0x9AA8B8,
        "makefile" => 0xE0A45A,
        "diff" => 0x7FC28A,
        "latex" => 0x6BC2A0,
        "properties" => 0xC9AE6A,
        "dockerfile" => 0x3FA7F0,
        _ => 0x9AA3B2,
    };
    Color32::from_rgb(((hex >> 16) & 0xFF) as u8, ((hex >> 8) & 0xFF) as u8, (hex & 0xFF) as u8)
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

/// Draw a small coloured file badge (e.g. `RS`, `PY`, `{}`).
pub fn draw_badge(painter: &Painter, rect: Rect, lang_id: &str, badge: &str, pal: &Palette) {
    let color = language_color(lang_id);
    let surface = pal.editor_bg;
    let bg = if pal.dark { mix(color, surface, 0.82) } else { mix(color, Color32::from_rgb(0xFB, 0xFB, 0xFB), 0.86) };
    let fg = if pal.dark { mix(color, Color32::from_rgb(0xFF, 0xFF, 0xFF), 0.22) } else { mix(color, Color32::from_rgb(0x10, 0x12, 0x16), 0.18) };
    let radius = (rect.width() * 0.25).round() as u8;
    painter.rect_filled(rect, CornerRadius::same(radius), bg);
    let len = badge.chars().count();
    let size = match len {
        0 => rect.height() * 0.5,
        1 => rect.height() * 0.62,
        2 => rect.height() * 0.46,
        _ => rect.height() * 0.36,
    };
    painter.text(
        rect.center() + vec2(0.0, 0.2),
        Align2::CENTER_CENTER,
        badge,
        FontId::new(size, FontFamily::Name("semibold".into())),
        fg,
    );
}
