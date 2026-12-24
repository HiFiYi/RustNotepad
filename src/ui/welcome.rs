//! The start page shown when no document is open.

use std::path::PathBuf;

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, CursorIcon, Id, Layout, Rect, Sense,
    Shadow, Stroke, StrokeKind, Ui, UiBuilder,
};

use crate::app::{App, Cmd};
use crate::icons::{draw_badge, draw_icon, draw_logo, Icon};
use crate::language;
use crate::settings::{pretty_path, relative_time};
use crate::theme::{font_medium, font_regular, font_semibold, Palette};
use crate::widgets::{fade_rgba, link_button, text_width};

impl App {
    pub(crate) fn welcome(&mut self, ui: &mut Ui, pal: &Palette) {
        let full = ui.available_rect_before_wrap();
        if full.width() < 200.0 || full.height() < 120.0 {
            return;
        }
        ui.advance_cursor_after_rect(full);
        let painter = ui.painter().with_clip_rect(full);
        painter.rect_filled(full, CornerRadius::ZERO, pal.editor_bg);
        self.welcome_decor(ui, full, pal);

        let cw = 820.0_f32.min(full.width() - 56.0);
        let x0 = full.center().x - cw / 2.0;
        let card_gap = 14.0;
        let card_w = (cw - 2.0 * card_gap) / 3.0;
        let card_h = 98.0;
        let base_h = 80.0 + 24.0 + card_h + 26.0 + 26.0 + 22.0 + 36.0;

        // Existing recent files, newest first.
        let all_recent: Vec<(String, PathBuf)> = self
            .settings
            .recent
            .iter()
            .filter_map(|s| {
                let p = PathBuf::from(s);
                if p.is_file() {
                    Some((s.clone(), p))
                } else {
                    None
                }
            })
            .collect();
        let max_rows_by_height = (((full.height() - base_h - 30.0) / 46.0).floor().max(0.0)) as usize;
        let rows = all_recent.len().min(5).min(max_rows_by_height.max(1));
        let empty_box = all_recent.is_empty() || rows == 0;
        let recents_h = if empty_box { 66.0 } else { rows as f32 * 46.0 };
        let total_h = base_h + recents_h;
        let top = full.top() + ((full.height() - total_h) * 0.5).clamp(22.0, 150.0);

        // ---------------- Header
        let logo = Rect::from_min_size(pos2(x0, top), vec2(56.0, 56.0));
        draw_logo(&painter, logo, pal);
        let tx = logo.right() + 17.0;
        painter.text(pos2(tx, top + 1.0), Align2::LEFT_TOP, "RustNotepad", font_semibold(30.0), pal.text);
        let subtitle = "为速度而生的现代文本编辑器";
        let sub_font = font_regular(13.2);
        painter.text(pos2(tx + 1.0, top + 43.0), Align2::LEFT_TOP, subtitle, sub_font.clone(), pal.muted);
        let sub_w = text_width(ui, subtitle, sub_font);
        let pill_rect = Rect::from_min_size(pos2(tx + sub_w + 12.0, top + 43.0), vec2(54.0, 20.0));
        painter.rect_filled(pill_rect, CornerRadius::same(10), pal.accent_soft);
        painter.text(pill_rect.center() + vec2(0.0, 0.4), Align2::CENTER_CENTER, format!("v{}", crate::app::APP_VERSION), font_medium(10.8), pal.accent);
        painter.text(
            pos2(tx + 1.0, top + 63.0),
            Align2::LEFT_TOP,
            "保留 Notepad++ 的顺手，换上 Rust 的原生速度与现代界面。",
            font_regular(12.0),
            pal.faint,
        );

        // ---------------- Quick action cards
        let mut chosen: Option<Cmd> = None;
        let cards_y = top + 80.0 + 24.0;
        let cards = [
            (Icon::NewFile, "新建文件", "从空白开始，立即投入写作", "⌘N", Cmd::NewFile),
            (Icon::OpenFile, "打开文件", "继续编辑磁盘上的现有文件", "⌘O", Cmd::OpenFile),
            (Icon::OpenFolder, "打开文件夹", "把整个项目装进侧边栏浏览", "⇧⌘O", Cmd::OpenFolder),
        ];
        for (i, (icon, title, desc, key, cmd)) in cards.into_iter().enumerate() {
            let rect = Rect::from_min_size(pos2(x0 + i as f32 * (card_w + card_gap), cards_y), vec2(card_w, card_h));
            let id = Id::unique(("welcome_card", i));
            let resp = ui.interact(rect, id, Sense::click());
            let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.10);
            let lift = t * 2.0;
            let r = rect.translate(vec2(0.0, -lift));
            if t > 0.01 {
                painter.add(Shadow { offset: [0, 8], blur: 26, spread: 0, color: fade_rgba(pal.shadow, t * 0.85) }.as_shape(r, 12.0));
            }
            let fill = crate::icons::mix(pal.panel_card, pal.card_hover, t);
            painter.rect_filled(r, CornerRadius::same(12), fill);
            let stroke = crate::icons::mix(pal.border_soft, pal.accent, t * 0.55);
            painter.rect_stroke(r, CornerRadius::same(12), Stroke::new(1.0, stroke), StrokeKind::Inside);
            // icon tile
            let tile = Rect::from_min_size(pos2(r.left() + 16.0, r.top() + 15.0), vec2(34.0, 34.0));
            painter.rect_filled(tile, CornerRadius::same(9), pal.accent_soft);
            draw_icon(&painter, Rect::from_center_size(tile.center(), vec2(19.0, 19.0)), icon, pal.accent, 1.65);
            // shortcut pill
            let kfont = font_medium(10.8);
            let kw = text_width(ui, key, kfont.clone()) + 14.0;
            let krect = Rect::from_min_size(pos2(r.right() - 14.0 - kw, r.top() + 18.0), vec2(kw, 21.0));
            painter.rect_filled(krect, CornerRadius::same(6), if pal.dark { pal.editor_bg } else { pal.card_hover });
            painter.rect_stroke(krect, CornerRadius::same(6), Stroke::new(1.0, pal.border_soft), StrokeKind::Inside);
            painter.text(krect.center() + vec2(0.0, 0.4), Align2::CENTER_CENTER, key, kfont, pal.muted);
            painter.text(pos2(r.left() + 16.0, r.top() + 59.0), Align2::LEFT_TOP, title, font_semibold(14.2), pal.text);
            painter.text(pos2(r.left() + 16.0, r.top() + 79.0), Align2::LEFT_TOP, desc, font_regular(11.3), pal.muted);
            if resp.clicked() {
                chosen = Some(cmd);
            }
            let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
            let _ = resp;
        }

        // ---------------- Recents header
        let rec_head_y = cards_y + card_h + 26.0;
        draw_icon(&painter, Rect::from_min_size(pos2(x0, rec_head_y), vec2(16.0, 16.0)), Icon::Clock, pal.muted, 1.5);
        painter.text(pos2(x0 + 23.0, rec_head_y + 8.0), Align2::LEFT_CENTER, "最近打开", font_semibold(13.5), pal.text);

        let actions_rect = Rect::from_min_size(pos2(x0 + cw - 300.0, rec_head_y - 4.0), vec2(300.0, 26.0));
        let mut act_ui = ui.new_child(UiBuilder::new().max_rect(actions_rect).layout(Layout::right_to_left(Align::Center)));
        act_ui.spacing_mut().item_spacing.x = 4.0;
        if !self.settings.recent.is_empty() && link_button(&mut act_ui, None, "清除记录", true, pal).clicked() {
            chosen = Some(Cmd::ClearRecent);
        }
        if link_button(&mut act_ui, Some(Icon::Sparkle), "打开示例项目", true, pal).clicked() {
            chosen = Some(Cmd::OpenDemo);
        }

        // ---------------- Recents rows
        let rows_y = rec_head_y + 28.0;
        if empty_box {
            let rect = Rect::from_min_size(pos2(x0, rows_y), vec2(cw, 62.0));
            let resp = ui.interact(rect, Id::unique("welcome_empty_recent"), Sense::click());
            let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.10);
            painter.rect_filled(rect, CornerRadius::same(10), crate::icons::mix(pal.editor_bg, pal.panel_card, 0.55 + 0.45 * t));
            painter.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, if t > 0.01 { crate::icons::mix(pal.border_soft, pal.accent, t * 0.4) } else { pal.border_soft }), StrokeKind::Inside);
            let center_y = rect.center().y;
            let text = "还没有最近文件，点击这里打开内置示例项目，快速体验 RustNotepad";
            let font = font_regular(12.2);
            let tw = text_width(ui, text, font.clone());
            let start_x = rect.center().x - (tw + 26.0) / 2.0;
            draw_icon(&painter, Rect::from_min_size(pos2(start_x, center_y - 8.0), vec2(16.0, 16.0)), Icon::Sparkle, pal.accent, 1.5);
            painter.text(pos2(start_x + 25.0, center_y + 0.4), Align2::LEFT_CENTER, text, font, pal.muted);
            if resp.clicked() {
                chosen = Some(Cmd::OpenDemo);
            }
            let _ = resp.on_hover_cursor(CursorIcon::PointingHand);
        } else {
            for (i, (raw, path)) in all_recent.iter().take(rows).enumerate() {
                let r = Rect::from_min_size(pos2(x0, rows_y + i as f32 * 46.0), vec2(cw, 44.0));
                let resp = ui.interact(r, Id::unique(("welcome_recent", i)), Sense::click());
                let t = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.08);
                let painter_r = ui.painter().with_clip_rect(full);
                if t > 0.01 {
                    painter_r.rect_filled(r.shrink2(vec2(0.0, 2.0)), CornerRadius::same(9), fade_rgba(pal.card_hover, t));
                    painter_r.rect_stroke(r.shrink2(vec2(0.0, 2.0)), CornerRadius::same(9), Stroke::new(1.0, fade_rgba(pal.border_soft, t)), StrokeKind::Inside);
                }
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| raw.clone());
                let parent = path.parent().map(pretty_path).unwrap_or_default();
                let lang = language::detect_language(Some(path), "");
                let badge = Rect::from_min_size(pos2(r.left() + 12.0, r.center().y - 10.0), vec2(20.0, 20.0));
                draw_badge(&painter_r, badge, lang.id, lang.badge, pal);
                let max_text_w = (r.width() - 64.0 - 190.0).max(140.0);
                let name_font = font_medium(13.2);
                let parent_font = font_regular(11.0);
                let name_shown = crate::widgets::truncate_with_ellipsis(ui, &name, name_font.clone(), max_text_w);
                painter_r.text(pos2(badge.right() + 11.0, r.center().y - 8.0), Align2::LEFT_CENTER, name_shown, name_font, pal.text);
                let parent_shown = crate::widgets::truncate_with_ellipsis(ui, &parent, parent_font.clone(), max_text_w);
                painter_r.text(pos2(badge.right() + 11.0, r.center().y + 9.0), Align2::LEFT_CENTER, parent_shown, parent_font, pal.muted);
                let time_text = std::fs::metadata(path)
                    .and_then(|m| m.modified())
                    .map(relative_time)
                    .unwrap_or_else(|_| "未知".to_owned());
                let time_color = crate::icons::mix(pal.faint, pal.muted, t);
                painter_r.text(pos2(r.right() - 34.0, r.center().y + 0.4), Align2::RIGHT_CENTER, &time_text, font_regular(11.3), time_color);
                let arrow_rect = Rect::from_center_size(pos2(r.right() - 16.0, r.center().y), vec2(14.0, 14.0));
                draw_icon(&painter_r, arrow_rect, Icon::ChevronRight, crate::icons::mix(pal.faint, pal.accent, t), 1.6);
                if resp.clicked() {
                    chosen = Some(Cmd::OpenRecent(raw.clone()));
                }
                let _ = resp.on_hover_cursor(CursorIcon::PointingHand);
            }
        }

        // ---------------- Tip bar
        let tip_y = rows_y + recents_h + 20.0;
        let tip_rect = Rect::from_min_size(pos2(x0, tip_y), vec2(cw, 36.0));
        painter.rect_filled(tip_rect, CornerRadius::same(10), crate::icons::mix(pal.editor_bg, pal.panel_card, 0.6));
        painter.rect_stroke(tip_rect, CornerRadius::same(10), Stroke::new(1.0, pal.border_soft), StrokeKind::Inside);
        draw_icon(&painter, Rect::from_min_size(pos2(tip_rect.left() + 14.0, tip_rect.center().y - 8.0), vec2(16.0, 16.0)), Icon::Sparkle, pal.accent, 1.5);
        painter.text(
            pos2(tip_rect.left() + 39.0, tip_rect.center().y + 0.4),
            Align2::LEFT_CENTER,
            "小贴士：按 ⌘F 查找当前文件，按 ⌘L 跳转到指定行，按 ⌥⌘F 打开替换。",
            font_regular(12.0),
            pal.muted,
        );

        if let Some(cmd) = chosen {
            self.execute(cmd, ui.ctx());
        }
    }

    fn welcome_decor(&self, ui: &mut Ui, full: Rect, pal: &Palette) {
        let p = ui.painter().with_clip_rect(full);
        // Soft ambient colour blobs.
        let accent_a = if pal.dark { 18.0 } else { 13.0 } as f32 / 255.0;
        let blue = Color32::from_rgb(0x3D, 0x7E, 0xE8);
        let blue_a = if pal.dark { 11.0 } else { 9.0 } as f32 / 255.0;
        let r1 = 230.0;
        p.circle_filled(pos2(full.right() - 40.0, full.top() + 10.0), r1, fade_rgba(pal.accent, accent_a));
        p.circle_filled(pos2(full.right() - 150.0, full.top() + 20.0), r1 * 0.62, fade_rgba(pal.accent, accent_a * 0.8));
        p.circle_filled(pos2(full.left() + 40.0, full.bottom() - 20.0), 220.0, fade_rgba(blue, blue_a));
        // Dot grid in the top-right corner.
        let dot_color = fade_rgba(pal.faint, if pal.dark { 0.32 } else { 0.38 });
        let cols = 11;
        let rows = 9;
        let spacing = 18.0;
        let grid_x = full.right() - 22.0 - (cols as f32) * spacing;
        let grid_y = full.top() + 18.0;
        for r in 0..rows {
            for c in 0..cols {
                let alpha = 1.0 - ((r as f32 / rows as f32) * 0.55 + (c as f32 / cols as f32) * 0.35);
                p.circle_filled(pos2(grid_x + c as f32 * spacing, grid_y + r as f32 * spacing), 1.15, fade_rgba(dot_color, alpha));
            }
        }
        // Faint oversized prompt glyph bottom-right.
        let w = 240.0;
        let base_x = full.right() - w - 48.0;
        let base_y = full.bottom() - w * 0.62 - 40.0;
        let glyph = fade_rgba(pal.text, if pal.dark { 0.035 } else { 0.04 });
        let stroke = Stroke::new(w * 0.10, glyph);
        p.add(egui::Shape::line(
            vec![
                pos2(base_x + w * 0.08, base_y + w * 0.10),
                pos2(base_x + w * 0.38, base_y + w * 0.40),
                pos2(base_x + w * 0.08, base_y + w * 0.70),
            ],
            stroke,
        ));
        p.line_segment([pos2(base_x + w * 0.50, base_y + w * 0.70), pos2(base_x + w * 0.86, base_y + w * 0.70)], stroke);
    }
}
