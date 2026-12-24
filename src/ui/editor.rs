//! The editor surface: TextEdit with syntect layout, active-line underlay, gutter and find highlights.

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, Frame, Margin, Rect, ScrollArea, TextEdit,
    Ui, UiBuilder,
};
use eframe::egui::text::{CCursor, CCursorRange};
use eframe::egui::text_edit::TextEditState;

use crate::app::{clamp_ccursor_range, cursor_info, editor_id, App};
use crate::highlight::build_job;
use crate::icons::mix;
use crate::theme::{font_mono, font_mono_medium, Palette};

pub const PAD_L: i8 = 18;
pub const PAD_R: i8 = 28;
pub const PAD_T: i8 = 12;
pub const PAD_B: i8 = 64;

struct LineRow {
    line: usize,
    top: f32,
    height: f32,
}

struct EditorPass {
    rows: Vec<LineRow>,
    changed: bool,
    active_line: usize,
}

/// Y range (relative to galley origin) of a 0-based logical line, including wrapped rows.
fn line_y_range(galley: &egui::Galley, line0: usize) -> Option<(f32, f32)> {
    let mut current = 0usize;
    let mut at_line_start = true;
    let mut found = false;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for placed in &galley.rows {
        if at_line_start {
            current += 1;
        }
        let idx = current.saturating_sub(1);
        if idx == line0 {
            found = true;
            min_y = min_y.min(placed.pos.y);
            max_y = max_y.max(placed.pos.y + placed.row.size.y);
            if placed.ends_with_newline {
                break;
            }
        } else if idx > line0 {
            break;
        }
        at_line_start = placed.ends_with_newline;
    }
    if found {
        Some((min_y, max_y))
    } else {
        None
    }
}

fn collect_rows(galley: &egui::Galley, galley_pos: egui::Pos2) -> Vec<LineRow> {
    let mut rows = Vec::with_capacity(galley.rows.len().min(4096));
    let mut line = 1usize;
    let mut at_start = true;
    for placed in &galley.rows {
        if at_start {
            rows.push(LineRow {
                line,
                top: galley_pos.y + placed.pos.y,
                height: placed.row.size.y,
            });
        }
        if placed.ends_with_newline {
            line += 1;
            at_start = true;
        } else {
            at_start = false;
        }
    }
    rows
}

impl App {
    pub(crate) fn editor_area(&mut self, ui: &mut Ui, pal: &Palette) {
        let Some(idx) = self.active else { return };
        let ctx = ui.ctx().clone();
        let font_size = self.settings.font_size;
        let line_height = (font_size * 1.62).round().max(font_size + 7.0);
        let char_w = font_size * 0.6;
        let line_count = self.docs[idx].line_count();
        let digits = line_count.max(1).to_string().len();
        let gutter_w = ((digits as f32) * char_w + 42.0).clamp(60.0, 116.0);

        let full_rect = ui.available_rect_before_wrap();
        if full_rect.height() < 20.0 || full_rect.width() < 80.0 {
            return;
        }
        let gutter_rect = Rect::from_min_max(full_rect.min, pos2(full_rect.left() + gutter_w, full_rect.bottom()));
        let text_rect = Rect::from_min_max(pos2(gutter_rect.right(), full_rect.top()), full_rect.max);
        ui.painter().rect_filled(full_rect, CornerRadius::ZERO, pal.editor_bg);

        let doc_id = self.docs[idx].id;
        let ed_id = editor_id(doc_id);

        // Apply pending selection from find / goto / undo before rendering.
        if let Some(sel) = self.docs[idx].pending_selection.take() {
            let total = self.docs[idx].char_count();
            let p = sel.primary.min(total);
            let s = sel.secondary.min(total);
            let mut state = TextEditState::load(&ctx, ed_id).unwrap_or_default();
            state.cursor.set_char_range(Some(CCursorRange {
                primary: CCursor::new(p),
                secondary: CCursor::new(s),
                h_pos: None,
            }));
            state.store(&ctx, ed_id);
            if sel.scroll {
                self.docs[idx].pending_scroll = Some(p);
            }
            if sel.focus {
                self.focus_editor = true;
            }
        }
        if self.focus_editor {
            ctx.memory_mut(|m| m.request_focus(ed_id));
            self.focus_editor = false;
        }

        // Keep cursor metadata fresh even if this frame does not emit a new range.
        if let Some(state) = TextEditState::load(&ctx, ed_id) {
            if let Some(mut range) = state.cursor.char_range() {
                let total = self.docs[idx].char_count();
                clamp_ccursor_range(&mut range, total);
                let info = cursor_info(&self.docs[idx].text, range.primary.index.0, range.secondary.index.0);
                self.docs[idx].cursor = info;
            }
        }

        let theme = self.theme;
        {
            let engine = &self.engine;
            let doc = &mut self.docs[idx];
            doc.refresh_highlight(engine, theme, false);
        }

        // Find highlights (absolute byte ranges).
        let mut overlays: Vec<(std::ops::Range<usize>, Color32)> = Vec::new();
        if self.find.open && self.find.doc_id == Some(doc_id) {
            for (i, (s, e)) in self.find.matches.iter().enumerate() {
                if self.find.current == Some(i) {
                    continue;
                }
                overlays.push((*s..*e, pal.find_match));
            }
            if let Some((s, e)) = self.find.current_range() {
                overlays.push((s..e, pal.find_current));
            }
        }

        let font_id = font_mono(font_size);
        let editor_bg = pal.editor_bg;
        let editor_fg = pal.editor_fg;
        let word_wrap = self.settings.word_wrap;
        let viewport_w = (text_rect.width() - 12.0).max(80.0);
        let wrap_width = if word_wrap {
            Some((viewport_w - (PAD_L as f32 + PAD_R as f32)).max(60.0))
        } else {
            None
        };
        let scroll_id_salt = ("editor_scroll", doc_id);
        let mut text_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(text_rect)
                .layout(egui::Layout::top_down(Align::Min)),
        );

        let result: EditorPass = {
            let doc = &mut self.docs[idx];
            let active_line0 = doc.cursor.line.saturating_sub(1);
            let pending_scroll = doc.pending_scroll.take();
            let text = &mut doc.text;
            let highlight = &doc.highlight;
            let overlays_ref = &overlays;

            let scroll_out = ScrollArea::both()
                .id_salt(scroll_id_salt)
                .auto_shrink([false, false])
                .show(&mut text_ui, |ui| {
                    let origin = ui.cursor().min;
                    let wrap = wrap_width.unwrap_or(f32::INFINITY);
                    let pre_job = build_job(
                        text,
                        highlight,
                        font_id.clone(),
                        line_height,
                        editor_fg,
                        editor_bg,
                        wrap,
                        overlays_ref,
                    );
                    let pre_galley = ui.ctx().fonts_mut(|f| f.layout_job(pre_job));
                    if let Some((min_y, max_y)) = line_y_range(&pre_galley, active_line0) {
                        let r = Rect::from_min_max(
                            pos2(origin.x, origin.y + PAD_T as f32 + min_y),
                            pos2(origin.x + 24_000.0, origin.y + PAD_T as f32 + max_y),
                        );
                        ui.painter().rect_filled(r, CornerRadius::ZERO, pal.active_line);
                    }

                    let mut layouter = |ui: &Ui, buf: &dyn egui::TextBuffer, _wrap_from_te: f32| {
                        let job = build_job(
                            buf.as_str(),
                            highlight,
                            font_id.clone(),
                            line_height,
                            editor_fg,
                            editor_bg,
                            wrap,
                            overlays_ref,
                        );
                        ui.fonts_mut(|f| f.layout_job(job))
                    };

                    let output = TextEdit::multiline(text)
                        .id(ed_id)
                        .frame(Frame::NONE)
                        .margin(Margin { left: PAD_L, right: PAD_R, top: PAD_T, bottom: PAD_B })
                        .desired_width(viewport_w)
                        .font(font_id.clone())
                        .text_color(editor_fg)
                        .lock_focus(true)
                        .layouter(&mut layouter)
                        .show(ui);

                    if let Some(char_idx) = pending_scroll {
                        let total = text.chars().count();
                        let rect = output.galley.pos_from_cursor(CCursor::new(char_idx.min(total)));
                        let abs = rect.translate(output.galley_pos.to_vec2());
                        let target = Rect::from_center_size(
                            abs.center(),
                            vec2(abs.width().max(1.0), (line_height * 8.0).max(abs.height())),
                        );
                        ui.scroll_to_rect(target, Some(Align::Center));
                    }

                    let rows = collect_rows(&output.galley, output.galley_pos);
                    let cursor = output.cursor_range.map(|range| {
                        let range = {
                            let mut r = range;
                            clamp_ccursor_range(&mut r, text.chars().count());
                            r
                        };
                        cursor_info(text, range.primary.index.0, range.secondary.index.0)
                    });
                    (rows, cursor)
                });
            let (rows, cursor) = scroll_out.inner;
            if let Some(info) = cursor {
                doc.cursor = info;
            }
            let changed = doc.sync_revision();
            // Take an initial selection if the user hasn't moved the caret yet: TextEdit focuses at end for new docs,
            // but for a brand new empty document both are equivalent.
            EditorPass {
                rows,
                changed,
                active_line: doc.cursor.line,
            }
        };

        // Paint the gutter over the left column, using the freshly rendered galley geometry.
        let painter = ui.painter().with_clip_rect(full_rect);
        painter.rect_filled(gutter_rect, CornerRadius::ZERO, pal.gutter_bg);
        let active_line = result.active_line;
        let active_row = result.rows.iter().find(|r| r.line == active_line);
        if let Some(row) = active_row {
            let r = Rect::from_min_max(
                pos2(gutter_rect.left(), row.top),
                pos2(gutter_rect.right(), row.top + row.height),
            );
            painter.rect_filled(r, CornerRadius::ZERO, pal.active_line);
        }
        painter.rect_filled(
            Rect::from_min_max(
                pos2(gutter_rect.right() - 1.0, full_rect.top()),
                pos2(gutter_rect.right(), full_rect.bottom()),
            ),
            CornerRadius::ZERO,
            pal.border_soft,
        );
        if let Some(row) = active_row {
            painter.rect_filled(
                Rect::from_min_max(
                    pos2(gutter_rect.left(), row.top + 5.0),
                    pos2(gutter_rect.left() + 2.5, (row.top + row.height - 5.0).max(row.top + 6.0)),
                ),
                CornerRadius::same(1),
                pal.accent,
            );
        }
        let number_font = font_mono_medium((font_size - 1.2).max(9.0));
        for row in &result.rows {
            if row.top + row.height < full_rect.top() - line_height || row.top > full_rect.bottom() + line_height {
                continue;
            }
            let is_active = row.line == active_line;
            let color = if is_active {
                mix(pal.accent, pal.muted, 0.25)
            } else {
                pal.faint
            };
            painter.text(
                pos2(gutter_rect.right() - 19.0, row.top + row.height * 0.5 + 0.4),
                Align2::RIGHT_CENTER,
                row.line.to_string(),
                number_font.clone(),
                color,
            );
        }
        ui.advance_cursor_after_rect(full_rect);

        if result.changed && self.find.open {
            self.find.mark_dirty(false);
        }
    }

}
