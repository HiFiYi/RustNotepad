//! Top-level layout and persistent chrome: menu bar, toolbar, tabs, breadcrumb, status bar, find bar.

use eframe::egui::scroll_area::ScrollBarVisibility;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, CentralPanel, Color32, CornerRadius, Frame, Id, Key, Layout,
    Modifiers, Panel, Rangef, Rect, Response, ScrollArea, Sense, Stroke, Ui, UiBuilder,
};

use crate::app::{App, MenuKind, OpenMenu, ToastKind, APP_NAME, APP_VERSION};
use crate::document::{byte_at_char, indent_label};
use crate::find::StepOutcome;
use crate::icons::{draw_badge, draw_icon, draw_logo, Icon};
use crate::settings::pretty_path;
use crate::theme::{font_medium, font_regular, font_semibold, Palette};
use crate::widgets::{
    chip_button, icon_button, styled_input, text_button_sized, text_width, toolbar_button,
    truncate_with_ellipsis, ButtonKind,
};

pub(crate) fn app_ui(app: &mut App, ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    app.now = ctx.input(|i| i.time);
    app.frame_count += 1;
    app.find_in_files.poll();
    if app.find_in_files.running {
        ctx.request_repaint();
    }

    app.handle_dropped_files(&ctx);
    app.handle_close_request(&ctx);
    app.handle_shortcuts(&ctx);
    app.handle_modal_keys(&ctx);

    if let Some(shot) = &app.shot {
        if !shot.applied && shot.frame >= 2 {
            app.apply_shot_mode(&ctx);
            if let Some(shot) = &mut app.shot {
                shot.applied = true;
            }
        }
    }

    let pal = app.pal();

    Panel::top("top_chrome")
        .frame(Frame::NONE.fill(pal.menu_bg))
        .show(ui, |ui| {
            app.menu_bar(ui, &pal);
            if app.settings.show_toolbar {
                app.toolbar(ui, &pal);
            }
        });

    Panel::bottom("status_bar")
        .frame(Frame::NONE.fill(pal.status_bg))
        .show(ui, |ui| {
            app.status_bar(ui, &pal);
        });

    if app.settings.show_sidebar {
        let resp = Panel::left("sidebar_panel")
            .resizable(true)
            .default_size(app.settings.sidebar_width)
            .size_range(Rangef::new(200.0, 420.0))
            .show_separator_line(false)
            .frame(Frame::NONE.fill(pal.sidebar_bg))
            .show(ui, |ui| {
                app.sidebar(ui, &pal);
            });
        let width = resp.response.rect.width();
        if (width - app.settings.sidebar_width).abs() > 0.5 {
            app.settings.sidebar_width = width.clamp(200.0, 420.0);
        }
    }

    CentralPanel::default()
        .frame(Frame::NONE.fill(pal.editor_bg))
        .show(ui, |ui| {
            app.tab_bar(ui, &pal);
            if app.find.open {
                app.find_bar(ui, &pal);
            }
            if app.active_doc().is_some() {
                if app.settings.show_breadcrumb {
                    app.breadcrumb(ui, &pal);
                }
                app.editor_area(ui, &pal);
            } else {
                app.welcome(ui, &pal);
            }
        });

    app.menu_popup(&ctx, &pal);
    app.draw_modals(&ctx, &pal);
    app.draw_toasts(&ctx, &pal);
    app.draw_drop_overlay(&ctx, &pal);
    app.update_title(&ctx);
    app.maybe_shot(&ctx);
}

impl App {
    // ---------------------------------------------------------------- menu bar

    pub(crate) fn menu_bar(&mut self, ui: &mut Ui, pal: &Palette) {
        self.menu_anchors.clear();
        let height = 36.0;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, CornerRadius::ZERO, pal.menu_bg);
        painter.rect_filled(
            Rect::from_min_max(pos2(rect.left(), rect.bottom() - 1.0), rect.right_bottom()),
            CornerRadius::ZERO,
            pal.border_soft,
        );

        let logo_rect = Rect::from_min_size(pos2(rect.left() + 14.0, rect.center().y - 10.0), vec2(20.0, 20.0));
        draw_logo(&painter, logo_rect, pal);
        let brand_font = font_semibold(13.5);
        painter.text(
            pos2(logo_rect.right() + 9.0, rect.center().y + 0.4),
            Align2::LEFT_CENTER,
            APP_NAME,
            brand_font.clone(),
            pal.text,
        );
        let brand_w = text_width(ui, APP_NAME, brand_font);
        let mut x = logo_rect.right() + 9.0 + brand_w + 16.0;
        painter.rect_filled(
            Rect::from_min_size(pos2(x, rect.center().y - 8.0), vec2(1.0, 16.0)),
            CornerRadius::ZERO,
            pal.border,
        );
        x += 10.0;

        for (i, kind) in MenuKind::ALL.into_iter().enumerate() {
            let label = kind.label();
            let font = font_medium(13.0);
            let tw = text_width(ui, label, font.clone());
            let w = tw + 22.0;
            let brect = Rect::from_min_size(pos2(x, rect.center().y - 14.0), vec2(w, 28.0));
            let id = ui.scope_id().with(("menu_btn", i));
            let resp = ui.interact(brect, id, Sense::click());
            let is_open = self.open_menu.as_ref().map(|m| m.kind == kind && !m.above).unwrap_or(false);
            let any_top_open = self.open_menu.as_ref().map(|m| !m.above).unwrap_or(false);
            let hovered = resp.hovered();
            let t = ui.ctx().animate_bool_with_time(resp.id, hovered || is_open, 0.08);
            if is_open {
                painter.rect_filled(brect, CornerRadius::same(6), pal.accent_soft);
            } else if t > 0.0 {
                let base = if pal.dark {
                    Color32::from_rgba_premultiplied(255, 255, 255, 14)
                } else {
                    Color32::from_rgba_premultiplied(16, 22, 32, 14)
                };
                painter.rect_filled(brect, CornerRadius::same(6), crate::widgets::blend_alpha(base, t));
            }
            let color = if is_open {
                pal.accent
            } else if t > 0.4 {
                pal.text
            } else {
                pal.muted
            };
            painter.text(brect.center() + vec2(0.0, 0.4), Align2::CENTER_CENTER, label, font, color);
            self.menu_anchors.push((kind, brect));
            if resp.clicked() {
                if is_open {
                    self.open_menu = None;
                } else {
                    self.open_menu = Some(OpenMenu { kind, anchor: brect, above: false });
                }
            } else if any_top_open && hovered && !is_open {
                self.open_menu = Some(OpenMenu { kind, anchor: brect, above: false });
            }
            x += w + 2.0;
        }

        // Right side: version + build badge.
        let ver = format!("v{APP_VERSION}");
        let ver_font = font_regular(11.5);
        let ver_w = text_width(ui, &ver, ver_font.clone());
        painter.text(
            pos2(rect.right() - 16.0, rect.center().y + 0.4),
            Align2::RIGHT_CENTER,
            &ver,
            ver_font,
            pal.faint,
        );
        let pill_text = "原生 · Rust";
        let pill_font = font_medium(10.5);
        let pill_w = text_width(ui, pill_text, pill_font.clone()) + 18.0;
        let pill_rect = Rect::from_min_size(
            pos2(rect.right() - 16.0 - ver_w - 28.0, rect.center().y - 9.5),
            vec2(pill_w, 19.0),
        );
        painter.rect_filled(pill_rect, CornerRadius::same(9), pal.accent_soft);
        painter.text(pill_rect.center() + vec2(0.0, 0.3), Align2::CENTER_CENTER, pill_text, pill_font, pal.accent);
    }

    // ----------------------------------------------------------------- toolbar

    pub(crate) fn toolbar(&mut self, ui: &mut Ui, pal: &Palette) {
        let height = 42.0;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::ZERO, pal.toolbar_bg);
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(rect.left(), rect.bottom() - 1.0), rect.right_bottom()),
            CornerRadius::ZERO,
            pal.border_soft,
        );

        let right_w = 48.0;
        let left_rect = Rect::from_min_max(rect.min + vec2(10.0, 6.0), pos2(rect.right() - right_w, rect.bottom() - 6.0));
        let right_rect = Rect::from_min_max(pos2(rect.right() - right_w, rect.top() + 6.0), pos2(rect.right() - 10.0, rect.bottom() - 6.0));
        let mut clicked: Option<crate::app::Cmd> = None;
        let has_doc = self.active.is_some();

        let mut left = ui.new_child(UiBuilder::new().max_rect(left_rect).layout(Layout::left_to_right(Align::Center)));
        left.spacing_mut().item_spacing.x = 3.0;

        use crate::app::Cmd;
        if toolbar_button(&mut left, Icon::NewFile, "新建文件 (⌘N)", false, true, pal).clicked() {
            clicked = Some(Cmd::NewFile);
        }
        if toolbar_button(&mut left, Icon::OpenFile, "打开文件 (⌘O)", false, true, pal).clicked() {
            clicked = Some(Cmd::OpenFile);
        }
        if toolbar_button(&mut left, Icon::OpenFolder, "打开文件夹 (⇧⌘O)", false, true, pal).clicked() {
            clicked = Some(Cmd::OpenFolder);
        }
        toolbar_separator(&mut left, pal);
        if toolbar_button(&mut left, Icon::Save, "保存 (⌘S)", false, has_doc, pal).clicked() {
            clicked = Some(Cmd::Save);
        }
        if toolbar_button(&mut left, Icon::SaveAll, "全部保存 (⌥⌘S)", false, has_doc, pal).clicked() {
            clicked = Some(Cmd::SaveAll);
        }
        toolbar_separator(&mut left, pal);
        if toolbar_button(&mut left, Icon::Undo, "撤销 (⌘Z)", false, has_doc, pal).clicked() {
            clicked = Some(Cmd::Undo);
        }
        if toolbar_button(&mut left, Icon::Redo, "重做 (⇧⌘Z)", false, has_doc, pal).clicked() {
            clicked = Some(Cmd::Redo);
        }
        toolbar_separator(&mut left, pal);
        if toolbar_button(&mut left, Icon::Search, "查找 (⌘F)", self.find.open && !self.find.replace_mode, has_doc, pal).clicked() {
            clicked = Some(Cmd::Find);
        }
        if toolbar_button(&mut left, Icon::Replace, "替换 (⌥⌘F)", self.find.open && self.find.replace_mode, has_doc, pal).clicked() {
            clicked = Some(Cmd::Replace);
        }
        if toolbar_button(&mut left, Icon::FindInFiles, "在文件中查找 (⇧⌘F)", false, true, pal).clicked() {
            clicked = Some(Cmd::FindInFiles);
        }
        toolbar_separator(&mut left, pal);
        if toolbar_button(&mut left, Icon::Sidebar, "切换侧边栏 (⌘B)", self.settings.show_sidebar, true, pal).clicked() {
            clicked = Some(Cmd::ToggleSidebar);
        }
        if toolbar_button(&mut left, Icon::Wrap, "切换自动换行", self.settings.word_wrap, has_doc, pal).clicked() {
            clicked = Some(Cmd::ToggleWordWrap);
        }

        // Right: theme toggle.
        let mut right = ui.new_child(UiBuilder::new().max_rect(right_rect).layout(Layout::left_to_right(Align::Center)));
        if icon_button(&mut right, Icon::Theme, 32.0, 17.0, &format!("切换主题（当前：{}）", self.theme.name()), false, true, pal).clicked() {
            clicked = Some(Cmd::SetTheme(self.theme.toggled()));
        }

        if let Some(cmd) = clicked {
            self.execute(cmd, ui.ctx());
        }
    }

    // ----------------------------------------------------------------- tab bar

    pub(crate) fn tab_bar(&mut self, ui: &mut Ui, pal: &Palette) {
        let ctx = ui.ctx().clone();
        let width = ui.available_width();
        let height = 38.0;
        let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::ZERO, pal.tabbar_bg);
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(rect.left(), rect.bottom() - 1.0), rect.right_bottom()),
            CornerRadius::ZERO,
            pal.border_soft,
        );

        enum TabAction {
            Activate(usize),
            Close(u64),
        }
        let mut actions: Vec<TabAction> = Vec::new();
        let right_w = 42.0;
        let tabs_rect = Rect::from_min_max(rect.min, pos2(rect.right() - right_w, rect.bottom() - 1.0));
        let plus_rect = Rect::from_min_max(pos2(rect.right() - right_w + 4.0, rect.top() + 4.0), pos2(rect.right() - 8.0, rect.top() + 34.0));

        let title_font = font_medium(12.5);
        let mut child = ui.new_child(UiBuilder::new().max_rect(tabs_rect).layout(Layout::left_to_right(Align::Min)));
        let docs = &self.docs;
        let active_idx = self.active;
        let open_menu = self.open_menu.as_ref().map(|m| m.kind);
        let _ = open_menu;
        ScrollArea::horizontal()
            .id_salt("document_tabs_scroll")
            .scroll_bar_visibility(ScrollBarVisibility::AlwaysHidden)
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 0.0;
                    ui.set_min_height(height - 1.0);
                    if docs.is_empty() {
                        let tab_w = 150.0;
                        let (tab_rect, resp) = ui.allocate_exact_size(vec2(tab_w, height - 1.0), Sense::hover());
                        let painter = ui.painter();
                        painter.rect_filled(tab_rect, CornerRadius::ZERO, pal.tab_active_bg);
                        painter.rect_filled(
                            Rect::from_min_max(tab_rect.min, pos2(tab_rect.right(), tab_rect.top() + 2.5)),
                            CornerRadius::ZERO,
                            pal.accent,
                        );
                        let logo = Rect::from_min_size(pos2(tab_rect.left() + 13.0, tab_rect.center().y - 8.0), vec2(16.0, 16.0));
                        draw_logo(painter, logo, pal);
                        painter.text(
                            pos2(logo.right() + 8.0, tab_rect.center().y + 0.4),
                            Align2::LEFT_CENTER,
                            "开始",
                            font_medium(12.5),
                            pal.text,
                        );
                        let _ = resp;
                        return;
                    }
                    for (idx, doc) in docs.iter().enumerate() {
                        let is_active = active_idx == Some(idx);
                        let title_w = text_width(ui, &doc.title, title_font.clone());
                        let tab_w = (title_w + 82.0).clamp(126.0, 214.0);
                        let (tab_rect, resp) = ui.allocate_exact_size(vec2(tab_w, height - 1.0), Sense::click());
                        let hovered = resp.hovered();
                        let t = ui.ctx().animate_bool_with_time(resp.id, hovered, 0.08);
                        let painter = ui.painter();
                        let bg = if is_active {
                            pal.tab_active_bg
                        } else if t > 0.0 {
                            blend_color(pal.tabbar_bg, pal.tab_hover_bg, t)
                        } else {
                            Color32::TRANSPARENT
                        };
                        if bg != Color32::TRANSPARENT {
                            painter.rect_filled(tab_rect, CornerRadius::ZERO, bg);
                        }
                        // thin separator between inactive tabs
                        if !is_active {
                            painter.rect_filled(
                                Rect::from_min_max(pos2(tab_rect.right() - 1.0, tab_rect.top() + 9.0), pos2(tab_rect.right(), tab_rect.bottom() - 9.0)),
                                CornerRadius::ZERO,
                                pal.border_soft,
                            );
                        }
                        if is_active {
                            painter.rect_filled(
                                Rect::from_min_max(tab_rect.min, pos2(tab_rect.right(), tab_rect.top() + 2.5)),
                                CornerRadius::ZERO,
                                pal.accent,
                            );
                        }
                        let badge_rect = Rect::from_min_size(pos2(tab_rect.left() + 13.0, tab_rect.center().y - 8.0), vec2(16.0, 16.0));
                        draw_badge(painter, badge_rect, doc.language.id, doc.language.badge, pal);
                        let title_right = tab_rect.right() - 30.0;
                        let max_title_w = (title_right - (badge_rect.right() + 8.0)).max(20.0);
                        let shown = truncate_with_ellipsis(ui, &doc.title, title_font.clone(), max_title_w);
                        painter.text(
                            pos2(badge_rect.right() + 8.0, tab_rect.center().y + 0.4),
                            Align2::LEFT_CENTER,
                            shown,
                            title_font.clone(),
                            if is_active { pal.text } else if t > 0.5 { pal.text } else { pal.muted },
                        );
                        let pointer = ui.input(|i| i.pointer.interact_pos());
                        let close_rect = Rect::from_center_size(pos2(tab_rect.right() - 17.0, tab_rect.center().y), vec2(20.0, 20.0));
                        let over_close = pointer.map(|p| close_rect.contains(p)).unwrap_or(false) && hovered;
                        if over_close {
                            painter.circle_filled(close_rect.center(), 9.5, pal.card_hover);
                            draw_icon(painter, Rect::from_center_size(close_rect.center(), vec2(13.0, 13.0)), Icon::Close, if is_active { pal.text } else { pal.muted }, 1.5);
                        } else if doc.is_dirty() {
                            painter.circle_filled(close_rect.center(), 3.2, pal.accent);
                        } else if is_active {
                            draw_icon(painter, Rect::from_center_size(close_rect.center(), vec2(13.0, 13.0)), Icon::Close, pal.muted, 1.5);
                        }
                        if resp.clicked() {
                            if over_close {
                                actions.push(TabAction::Close(doc.id));
                            } else {
                                actions.push(TabAction::Activate(idx));
                            }
                        }
                        if resp.middle_clicked() {
                            actions.push(TabAction::Close(doc.id));
                        }
                        let tip = match &doc.path {
                            Some(p) => pretty_path(p),
                            None => "尚未保存的文档".to_owned(),
                        };
                        resp.on_hover_text(tip);
                    }
                });
            });

        let mut plus = ui.new_child(UiBuilder::new().max_rect(plus_rect).layout(Layout::left_to_right(Align::Center)));
        let new_clicked = icon_button(&mut plus, Icon::Plus, 28.0, 16.0, "新建文件 (⌘N)", false, true, pal).clicked();
        if new_clicked {
            self.execute(crate::app::Cmd::NewFile, &ctx);
        }
        for action in actions {
            match action {
                TabAction::Activate(idx) => self.activate_doc(idx, true),
                TabAction::Close(id) => self.request_close_tab(id, &ctx),
            }
        }
    }

    // -------------------------------------------------------------- breadcrumb

    pub(crate) fn breadcrumb(&mut self, ui: &mut Ui, pal: &Palette) {
        let height = 28.0;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, CornerRadius::ZERO, pal.editor_bg);
        painter.rect_filled(
            Rect::from_min_max(pos2(rect.left(), rect.bottom() - 1.0), rect.right_bottom()),
            CornerRadius::ZERO,
            pal.border_soft,
        );
        let Some(doc) = self.active_doc() else { return };
        let right_text = format!(
            "{}  ·  {}  ·  {}",
            doc.language.name,
            doc.line_ending.label(),
            doc.encoding.label()
        );
        let right_font = font_regular(11.3);
        let right_w = text_width(ui, &right_text, right_font.clone());
        painter.text(
            pos2(rect.right() - 16.0, rect.center().y + 0.4),
            Align2::RIGHT_CENTER,
            &right_text,
            right_font,
            pal.faint,
        );

        let left_clip = Rect::from_min_max(pos2(rect.left() + 16.0, rect.top()), pos2((rect.right() - right_w - 30.0).max(rect.left() + 40.0), rect.bottom()));
        let painter = painter.with_clip_rect(left_clip);
        let (segments, _is_path) = match &doc.path {
            Some(path) => {
                let pretty = pretty_path(path);
                let parts: Vec<String> = pretty.split(['/', '\\']).filter(|s| !s.is_empty()).map(|s| s.to_owned()).collect();
                (parts, true)
            }
            None => (vec![doc.title.clone()], false),
        };
        let seg_font = font_regular(12.0);
        let last_font = font_medium(12.0);
        let sep = "›";
        let sep_font = font_regular(12.0);
        let sep_w = text_width(ui, " › ", sep_font.clone());
        // Drop left segments if the path is too long, so the filename always stays visible.
        let mut widths: Vec<f32> = segments.iter().enumerate().map(|(i, s)| text_width(ui, s, if i + 1 == segments.len() { last_font.clone() } else { seg_font.clone() })).collect();
        let avail = left_clip.width();
        let total: f32 = widths.iter().sum::<f32>() + sep_w * segments.len().saturating_sub(1) as f32;
        let mut start = 0usize;
        let mut prefix_ellipsis = false;
        if total > avail && segments.len() > 2 {
            let mut used = 0.0;
            let mut idx = segments.len();
            while idx > 0 {
                idx -= 1;
                let w = widths[idx] + if idx + 1 < segments.len() { sep_w } else { 0.0 };
                if used + w + 30.0 > avail {
                    break;
                }
                used += w;
            }
            start = (idx + 1).min(segments.len().saturating_sub(1));
            prefix_ellipsis = start > 0;
            widths = widths[start..].to_vec();
        }
        let mut x = left_clip.left();
        if prefix_ellipsis {
            painter.text(pos2(x, rect.center().y + 0.4), Align2::LEFT_CENTER, "…", seg_font.clone(), pal.faint);
            x += text_width(ui, "…", seg_font.clone()) + sep_w;
            painter.text(pos2(x - sep_w * 0.5, rect.center().y + 0.4), Align2::CENTER_CENTER, sep, sep_font.clone(), pal.faint);
        }
        for (i, seg) in segments.iter().enumerate().skip(start) {
            let is_last = i + 1 == segments.len();
            let font = if is_last { last_font.clone() } else { seg_font.clone() };
            if is_last && matches!(&doc.path, Some(_)) {
                let icon_x = x;
                let file_rect = Rect::from_min_size(pos2(icon_x, rect.center().y - 7.0), vec2(14.0, 14.0));
                draw_badge(&painter, file_rect, doc.language.id, doc.language.badge, pal);
                x += 20.0;
            }
            painter.text(
                pos2(x, rect.center().y + 0.4),
                Align2::LEFT_CENTER,
                seg,
                font.clone(),
                if is_last { pal.text } else { pal.muted },
            );
            x += widths.get(i - start).copied().unwrap_or(0.0);
            if !is_last {
                painter.text(pos2(x + sep_w * 0.5, rect.center().y + 0.4), Align2::CENTER_CENTER, sep, sep_font.clone(), pal.faint);
                x += sep_w;
            }
        }
    }

    // -------------------------------------------------------------- status bar

    pub(crate) fn status_bar(&mut self, ui: &mut Ui, pal: &Palette) {
        let ctx = ui.ctx().clone();
        let height = 28.0;
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
        ui.painter().rect_filled(rect, CornerRadius::ZERO, pal.status_bg);
        ui.painter().rect_filled(
            Rect::from_min_max(rect.min, pos2(rect.right(), rect.top() + 1.0)),
            CornerRadius::ZERO,
            pal.border_soft,
        );

        let doc_opt = self.active_doc();
        let reserve_right = 430.0;
        let left_clip = Rect::from_min_max(pos2(rect.left() + 14.0, rect.top()), pos2((rect.right() - reserve_right).max(rect.left() + 120.0), rect.bottom()));
        let mut clicked_menu: Option<(MenuKind, Rect)> = None;
        let open_kind = self.open_menu.as_ref().map(|m| m.kind);
        let mut right_ui = ui.new_child(UiBuilder::new().max_rect(Rect::from_min_max(pos2(rect.left() + 80.0, rect.top()), pos2(rect.right() - 8.0, rect.bottom()))).layout(Layout::right_to_left(Align::Center)));
        right_ui.spacing_mut().item_spacing.x = 1.0;

        let mut encoding_anchor: Option<Rect> = None;
        if let Some(doc) = doc_opt {
            let zoom = (self.settings.font_size / crate::app::DEFAULT_FONT_SIZE * 100.0).round() as i32;
            let responses = [
                ("INS", None, "插入模式".to_owned()),
                (&format!("{zoom}%"), None, "缩放：⌘+ / ⌘- / ⌘0".to_owned()),
                (indent_label(doc.language), None, "缩进".to_owned()),
                (doc.line_ending.label(), Some(MenuKind::Encoding), "行尾符".to_owned()),
                (doc.encoding.label(), Some(MenuKind::Encoding), "文件编码".to_owned()),
            ];
            for (label, menu, tip) in responses {
                let label_owned = label.to_owned();
                let resp = status_item(&mut right_ui, &label_owned, tip.as_str(), menu.is_some(), menu == open_kind, pal);
                if label_owned == doc.encoding.label() {
                    encoding_anchor = Some(resp.rect);
                }
                if resp.clicked() {
                    if let Some(kind) = menu {
                        clicked_menu = Some((kind, resp.rect));
                    }
                }
            }
            let lang_resp = status_item(&mut right_ui, doc.language.name, "语法高亮语言", true, open_kind == Some(MenuKind::Language), pal);
            if lang_resp.clicked() {
                clicked_menu = Some((MenuKind::Language, lang_resp.rect));
            }
            status_dot(&mut right_ui, pal);

            // Left text
            let painter = ui.painter().with_clip_rect(left_clip);
            let mut x = left_clip.left();
            let main_font = font_medium(12.0);
            let muted_font = font_regular(12.0);
            let line_text = format!("行 {}, 列 {}", doc.cursor.line, doc.cursor.col);
            let line_w = text_width(ui, &line_text, main_font.clone());
            // little status dot
            let dot_color = if doc.is_dirty() { pal.accent } else { pal.success };
            painter.circle_filled(pos2(x + 3.0, rect.center().y), 3.0, dot_color);
            x += 14.0;
            painter.text(pos2(x, rect.center().y + 0.4), Align2::LEFT_CENTER, &line_text, main_font.clone(), pal.text);
            x += line_w + 14.0;
            if doc.cursor.has_selection() {
                let sel_text = format!("已选 {} 字符", doc.cursor.selected_chars);
                painter.circle_filled(pos2(x - 7.0, rect.center().y), 1.5, pal.faint);
                painter.text(pos2(x, rect.center().y + 0.4), Align2::LEFT_CENTER, &sel_text, muted_font.clone(), pal.muted);
                x += text_width(ui, &sel_text, muted_font.clone()) + 14.0;
            }
            let size_text = if let Some(path) = &doc.path {
                match std::fs::metadata(path) {
                    Ok(meta) => format!("{}  ·  {} 行", format_bytes(meta.len()), doc.line_count()),
                    Err(_) => format!("{} 行 · 未保存", doc.line_count()),
                }
            } else {
                format!("{} 行 · 未保存", doc.line_count())
            };
            if x + 120.0 < left_clip.right() {
                painter.circle_filled(pos2(x - 7.0, rect.center().y), 1.5, pal.faint);
                painter.text(pos2(x, rect.center().y + 0.4), Align2::LEFT_CENTER, &size_text, muted_font.clone(), pal.faint);
            }
        } else {
            let painter = ui.painter().with_clip_rect(rect);
            painter.text(pos2(rect.left() + 16.0, rect.center().y + 0.4), Align2::LEFT_CENTER, "就绪", font_regular(12.0), pal.muted);
            painter.text(
                pos2(rect.right() - 16.0, rect.center().y + 0.4),
                Align2::RIGHT_CENTER,
                "Rust · egui · syntect",
                font_regular(11.5),
                pal.faint,
            );
        }

        self.status_encoding_anchor = encoding_anchor;
        if let Some((kind, anchor)) = clicked_menu {
            let same_above_open = self
                .open_menu
                .as_ref()
                .map(|m| m.kind == kind && m.above)
                .unwrap_or(false);
            if same_above_open {
                self.open_menu = None;
            } else {
                self.open_menu = Some(OpenMenu { kind, anchor, above: true });
            }
            let _ = (ctx, open_kind);
        }
    }

    // ----------------------------------------------------------------- find bar

    pub(crate) fn find_bar(&mut self, ui: &mut Ui, pal: &Palette) {
        let ctx = ui.ctx().clone();
        let mut f = std::mem::take(&mut self.find);
        let bar_h = if f.replace_mode { 114.0 } else { 80.0 };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), bar_h), Sense::hover());
        let bg = crate::icons::mix(pal.editor_bg, pal.toolbar_bg, 0.55);
        ui.painter().rect_filled(rect, CornerRadius::ZERO, bg);
        ui.painter().rect_filled(
            Rect::from_min_max(pos2(rect.left(), rect.bottom() - 1.0), rect.right_bottom()),
            CornerRadius::ZERO,
            pal.border_soft,
        );

        let row_h = 30.0;
        let query_id = Id::unique("rn_find_query");
        let replace_id = Id::unique("rn_find_replace");
        let input_w = (rect.width() - 32.0 - 338.0).clamp(160.0, 560.0);
        let mut close_bar = false;
        let mut action_next: Option<bool> = None; // Some(true) next, Some(false) prev

        // Up / Down inside the query field cycles through recent queries.
        if f.query_focused && !f.history.is_empty() {
            let (up, down) = ctx.input_mut(|i| {
                (
                    i.consume_key(Modifiers::NONE, Key::ArrowUp),
                    i.consume_key(Modifiers::NONE, Key::ArrowDown),
                )
            });
            if up && f.history_step(true) {
                f.mark_dirty(true);
            }
            if down && f.history_step(false) {
                f.mark_dirty(true);
            }
        }

        // ---------- Row 1: query + count + navigation
        let row1 = Rect::from_min_size(pos2(rect.left() + 16.0, rect.top() + 8.0), vec2(rect.width() - 32.0, row_h));
        let mut rui = ui.new_child(UiBuilder::new().max_rect(row1).layout(Layout::left_to_right(Align::Center)));
        rui.spacing_mut().item_spacing = vec2(8.0, 0.0);
        let (icon_rect, _) = rui.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
        draw_icon(rui.painter(), icon_rect, Icon::Search, pal.faint, 1.5);
        rui.add_space(2.0);

        let want_query_focus = f.focus_query;
        f.focus_query = false;
        let qres = styled_input(&mut rui, query_id, &mut f.query, "查找…", input_w, row_h, 13.0, pal, want_query_focus);
        f.query_focused = ui.memory(|m| m.has_focus(query_id));
        if qres.changed {
            f.reset_history_nav();
            f.mark_dirty(true);
        }
        let enter_next = qres.enter && !qres.shift_enter;
        let enter_prev = qres.enter && qres.shift_enter;

        // Recompute before painting the count pill.
        self.sync_find_local(&ctx, &mut f);

        let count_text = f.count_label();
        let count_color = if f.error.is_some() {
            pal.danger
        } else if f.query.is_empty() || f.matches.is_empty() {
            pal.faint
        } else {
            pal.muted
        };
        let (count_rect, count_resp) = rui.allocate_exact_size(vec2(104.0, 28.0), Sense::hover());
        let count_shown = truncate_with_ellipsis(&rui, &count_text, font_medium(11.8), 100.0);
        rui.painter().text(count_rect.center() + vec2(0.0, 0.3), Align2::CENTER_CENTER, count_shown, font_medium(11.8), count_color);
        let count_resp = if let Some(err) = &f.error { count_resp.on_hover_text(err.clone()) } else { count_resp };
        let _ = count_resp;

        let nav_enabled = !f.matches.is_empty() && f.error.is_none();
        if icon_button(&mut rui, Icon::ArrowUp, 28.0, 15.0, "上一个匹配 (⇧↵)", false, nav_enabled, pal).clicked() {
            action_next = Some(false);
        }
        if icon_button(&mut rui, Icon::ArrowDown, 28.0, 15.0, "下一个匹配 (↵)", false, nav_enabled, pal).clicked() {
            action_next = Some(true);
        }
        if icon_button(&mut rui, Icon::Close, 28.0, 14.0, "关闭查找 (Esc)", false, true, pal).clicked() {
            close_bar = true;
        }

        // ---------- Row 2: replacement (replace mode only)
        if f.replace_mode {
            let row2 = Rect::from_min_size(pos2(rect.left() + 16.0, rect.top() + 44.0), vec2(rect.width() - 32.0, row_h));
            let mut rui2 = ui.new_child(UiBuilder::new().max_rect(row2).layout(Layout::left_to_right(Align::Center)));
            rui2.spacing_mut().item_spacing = vec2(8.0, 0.0);
            let (icon_rect, _) = rui2.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
            draw_icon(rui2.painter(), icon_rect, Icon::Replace, pal.faint, 1.5);
            rui2.add_space(2.0);
            let want_replace_focus = f.focus_replace;
            f.focus_replace = false;
            let rres = styled_input(&mut rui2, replace_id, &mut f.replacement, "替换为…", input_w, row_h, 13.0, pal, want_replace_focus);
            let can_replace = !f.query.is_empty() && f.error.is_none() && !f.matches.is_empty();
            let replace_clicked = text_button_sized(&mut rui2, "替换", 62.0, ButtonKind::Secondary, can_replace, pal).clicked();
            let replace_all_clicked = text_button_sized(&mut rui2, "全部替换", 86.0, ButtonKind::Secondary, can_replace, pal).clicked();
            let hint_x = rui2.cursor().min.x + 6.0;
            if can_replace {
                let hint = if f.use_regex {
                    "回车替换 · ⌘回车全部替换 · 支持 $1 捕获组"
                } else if f.escape_mode {
                    "回车替换 · ⌘回车全部替换 · 支持 \\n \\t 等转义"
                } else {
                    "回车替换 · ⌘回车全部替换"
                };
                rui2.painter().text(pos2(hint_x, row2.center().y + 0.3), Align2::LEFT_CENTER, hint, font_regular(11.3), pal.faint);
            }
            let do_replace = replace_clicked || (rres.enter && !rres.command_enter);
            let do_replace_all = replace_all_clicked || (rres.enter && rres.command_enter);
            if do_replace {
                if f.current_range().is_none() && !f.matches.is_empty() {
                    let cursor_byte = self.active_doc().map(|d| byte_at_char(&d.text, d.cursor.cursor_char)).unwrap_or(0);
                    f.step(true, cursor_byte);
                }
                self.replace_current_with(&ctx, &mut f);
            } else if do_replace_all {
                self.replace_all_with(&ctx, &mut f);
            }
            if rres.enter {
                f.focus_replace = true;
                ctx.request_repaint();
            }
        }

        // ---------- Options row: matching modes, scope, case and wrap
        let opts_y = if f.replace_mode { rect.top() + 80.0 } else { rect.top() + 44.0 };
        let opts_rect = Rect::from_min_size(pos2(rect.left() + 16.0, opts_y), vec2(rect.width() - 32.0, 28.0));
        let mut oui = ui.new_child(UiBuilder::new().max_rect(opts_rect).layout(Layout::left_to_right(Align::Center)));
        oui.spacing_mut().item_spacing = vec2(6.0, 0.0);
        if chip_button(&mut oui, "find_case", "Aa", f.match_case, "区分大小写", true, pal).clicked() {
            f.match_case = !f.match_case;
            f.mark_dirty(true);
        }
        if chip_button(&mut oui, "find_word", "W", f.whole_word, "全词匹配", true, pal).clicked() {
            f.whole_word = !f.whole_word;
            f.mark_dirty(true);
        }
        if chip_button(&mut oui, "find_regex", ".*", f.use_regex, "正则表达式（$1 捕获组）", true, pal).clicked() {
            f.use_regex = !f.use_regex;
            if f.use_regex {
                f.escape_mode = false;
            }
            f.mark_dirty(true);
        }
        if chip_button(&mut oui, "find_escape", "\\n", f.escape_mode, "扩展转义：\\n \\t \\r \\0 \\\\ \\xHH \\uXXXX", true, pal).clicked() {
            f.escape_mode = !f.escape_mode;
            if f.escape_mode {
                f.use_regex = false;
            }
            f.mark_dirty(true);
        }
        if chip_button(&mut oui, "find_scope", "选区", f.in_selection, "仅在当前选区内查找/替换（先选中文本再开启）", true, pal).clicked() {
            self.toggle_find_scope(&mut f);
        }
        if chip_button(&mut oui, "find_preserve", "保持大小写", f.preserve_case, "替换时保持匹配文本的大小写形式", true, pal).clicked() {
            f.preserve_case = !f.preserve_case;
        }
        if chip_button(&mut oui, "find_wrap", "循环", f.wrap_around, "到文件末尾/开头后回绕继续查找", true, pal).clicked() {
            f.wrap_around = !f.wrap_around;
        }
        let hint_x = oui.cursor().min.x + 4.0;
        let hint_avail = opts_rect.right() - hint_x - 2.0;
        if hint_avail > 70.0 {
            let hint = truncate_with_ellipsis(ui, "↑↓ 查找历史 · 回车下一个 · ⇧回车上一个", font_regular(11.0), hint_avail);
            oui.painter().with_clip_rect(opts_rect).text(
                pos2(hint_x, opts_rect.center().y + 0.4),
                Align2::LEFT_CENTER,
                hint,
                font_regular(11.0),
                pal.faint,
            );
        }

        // ---------- Navigation triggered by Enter or buttons
        if enter_next || enter_prev {
            action_next = Some(enter_next);
            f.focus_query = true;
            f.query_focused = true;
        }
        if let Some(forward) = action_next {
            self.sync_find_local(&ctx, &mut f);
            if !f.query.is_empty() && f.error.is_none() {
                let query = f.query.clone();
                if f.matches.is_empty() {
                    f.push_history(&query);
                } else {
                    let cursor_byte = self.active_doc().map(|d| byte_at_char(&d.text, d.cursor.cursor_char)).unwrap_or(0);
                    let (range, outcome) = f.step_with(forward, cursor_byte, f.wrap_around);
                    match range {
                        Some((s, e)) => {
                            self.set_selection_bytes(s, e, false, true);
                            f.push_history(&query);
                        }
                        None if outcome == StepOutcome::Blocked => {
                            let msg = if forward { "已到达文件末尾，未找到更多匹配" } else { "已到达文件开头，未找到更多匹配" };
                            self.toast(msg, ToastKind::Info);
                            f.push_history(&query);
                        }
                        None => {}
                    }
                }
            }
        }

        if close_bar {
            f.close();
            self.find = f;
            self.focus_editor = true;
            return;
        }
        self.find = f;
    }

}

fn blend_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

fn toolbar_separator(ui: &mut Ui, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(11.0, 22.0), Sense::hover());
    let x = rect.center().x.round() + 0.5;
    ui.painter().line_segment(
        [pos2(x, rect.top() + 2.0), pos2(x, rect.bottom() - 2.0)],
        Stroke::new(1.0, pal.border),
    );
}

fn status_item(ui: &mut Ui, label: &str, tip: &str, clickable: bool, active: bool, pal: &Palette) -> Response {
    let font = font_medium(11.5);
    let tw = text_width(ui, label, font.clone());
    let w = tw + 16.0;
    let sense = if clickable { Sense::click() } else { Sense::hover() };
    let (rect, resp) = ui.allocate_exact_size(vec2(w, 22.0), sense);
    let hovered = clickable && resp.hovered();
    if active {
        ui.painter().rect_filled(rect, CornerRadius::same(5), pal.accent_soft);
    } else if hovered {
        ui.painter().rect_filled(rect, CornerRadius::same(5), pal.card_hover);
    }
    let color = if active {
        pal.accent
    } else if hovered {
        pal.text
    } else if clickable {
        pal.muted
    } else {
        pal.faint
    };
    ui.painter().text(rect.center() + vec2(0.0, 0.4), Align2::CENTER_CENTER, label, font, color);
    let resp = if clickable { resp.on_hover_cursor(egui::CursorIcon::PointingHand) } else { resp };
    if !tip.is_empty() {
        resp.on_hover_text(tip)
    } else {
        resp
    }
}

fn status_dot(ui: &mut Ui, pal: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, 22.0), Sense::hover());
    ui.painter().circle_filled(rect.center(), 1.4, pal.faint);
}

fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

