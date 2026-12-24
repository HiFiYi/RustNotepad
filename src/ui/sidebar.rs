//! Sidebar: workspace folder tree and open-documents list.

use std::path::{Path, PathBuf};

use eframe::egui::{
    self, pos2, vec2, Align, Align2, CornerRadius, CursorIcon, Layout, Rect, ScrollArea, Sense, Stroke,
    Ui, UiBuilder,
};

use eframe::egui::scroll_area::ScrollBarVisibility;

use crate::app::{App, Cmd, FileNode, SidebarTab, ToastKind};
use crate::icons::{draw_badge, draw_icon, Icon};
use crate::language;
use crate::settings::pretty_path;
use crate::theme::{font_medium, font_regular, font_semibold, Palette};
use crate::widgets::{
    icon_button, link_button, text_button_sized, text_width, truncate_with_ellipsis, ButtonKind,
};

enum SidebarEvent {
    Toggle(PathBuf),
    OpenFile(PathBuf),
    ActivateDoc(usize),
    CloseDoc(u64),
    NewFile,
    OpenFileDialog,
    OpenFolderDialog,
    OpenDemo,
    Refresh,
}

impl App {
    pub(crate) fn sidebar(&mut self, ui: &mut Ui, pal: &Palette) {
        let full = ui.available_rect_before_wrap();
        if full.width() < 40.0 || full.height() < 40.0 {
            return;
        }
        ui.advance_cursor_after_rect(full);
        let mut root = ui.new_child(UiBuilder::new().max_rect(full).layout(Layout::top_down(Align::Min)));
        let mut events: Vec<SidebarEvent> = Vec::new();

        // ---------- Header with segmented tabs and actions
        let header_h = 40.0;
        let (header, _) = root.allocate_exact_size(vec2(full.width(), header_h), Sense::hover());
        root.painter().rect_filled(header, CornerRadius::ZERO, pal.sidebar_bg);
        root.painter().rect_filled(
            Rect::from_min_max(pos2(header.left(), header.bottom() - 1.0), header.right_bottom()),
            CornerRadius::ZERO,
            pal.border_soft,
        );
        let actions_w = 64.0;
        let tabs_rect = Rect::from_min_max(header.min + vec2(8.0, 4.0), pos2(header.right() - actions_w, header.bottom() - 4.0));
        let actions_rect = Rect::from_min_max(pos2(header.right() - actions_w, header.top() + 6.0), pos2(header.right() - 6.0, header.bottom() - 6.0));
        {
            let mut tabs_ui = root.new_child(UiBuilder::new().max_rect(tabs_rect).layout(Layout::left_to_right(Align::Center)));
            tabs_ui.spacing_mut().item_spacing.x = 2.0;
            let explorer_active = self.sidebar_tab == SidebarTab::Explorer;
            if sidebar_tab_button(&mut tabs_ui, "资源管理器", explorer_active, pal).clicked() {
                self.sidebar_tab = SidebarTab::Explorer;
                self.settings.sidebar_tab = "explorer".into();
            }
            let open_label = if self.docs.is_empty() { "已打开".to_owned() } else { format!("已打开 {}", self.docs.len()) };
            if sidebar_tab_button(&mut tabs_ui, &open_label, !explorer_active, pal).clicked() {
                self.sidebar_tab = SidebarTab::OpenDocs;
                self.settings.sidebar_tab = "open".into();
            }
        }
        {
            let mut act_ui = root.new_child(UiBuilder::new().max_rect(actions_rect).layout(Layout::right_to_left(Align::Center)));
            act_ui.spacing_mut().item_spacing.x = 0.0;
            if icon_button(&mut act_ui, Icon::OpenFolder, 26.0, 15.0, "打开文件夹 (⇧⌘O)", false, true, pal).clicked() {
                events.push(SidebarEvent::OpenFolderDialog);
            }
            if icon_button(&mut act_ui, Icon::Refresh, 26.0, 14.0, "刷新文件树", false, self.workspace.root.is_some(), pal).clicked() {
                events.push(SidebarEvent::Refresh);
            }
        }

        let content = Rect::from_min_max(pos2(full.left(), header.bottom()), full.max);

        match self.sidebar_tab {
            SidebarTab::Explorer => {
                if self.workspace.root.is_none() {
                    self.sidebar_empty_explorer(&mut root, content, pal, &mut events);
                } else {
                    // Workspace title row
                    let (ws_row, ws_resp) = root.allocate_exact_size(vec2(full.width(), 34.0), Sense::hover());
                    let painter = root.painter();
                    let folder_color = mix_color(pal.accent, pal.muted, 0.55);
                    let f = Rect::from_min_size(pos2(ws_row.left() + 12.0, ws_row.center().y - 8.0), vec2(16.0, 16.0));
                    draw_icon(painter, f, Icon::ChevronDown, pal.faint, 1.6);
                    let fi = Rect::from_min_size(pos2(ws_row.left() + 28.0, ws_row.center().y - 8.5), vec2(17.0, 17.0));
                    draw_icon(painter, fi, Icon::FolderOpen, folder_color, 1.5);
                    let name = truncate_with_ellipsis(&root, &self.workspace.root_name(), font_semibold(12.8), ws_row.width() - 64.0);
                    painter.text(pos2(fi.right() + 7.0, ws_row.center().y + 0.4), Align2::LEFT_CENTER, name, font_semibold(12.8), pal.text);
                    if let Some(root_path) = &self.workspace.root {
                        ws_resp.on_hover_text(pretty_path(root_path));
                    }

                    let tree_rect = Rect::from_min_max(pos2(content.left(), ws_row.bottom() + 2.0), content.max);
                    let mut tree_ui = root.new_child(UiBuilder::new().max_rect(tree_rect).layout(Layout::top_down(Align::Min)));
                    let active_path = self.active_doc().and_then(|d| d.path.clone());
                    if self.workspace.tree.is_empty() {
                        tree_ui.painter().text(
                            tree_ui.max_rect().center(),
                            Align2::CENTER_CENTER,
                            "这个文件夹是空的",
                            font_regular(12.0),
                            pal.faint,
                        );
                    } else {
                        let workspace = &self.workspace;
                        let row_w = self.settings.sidebar_width - 10.0;
                        ScrollArea::vertical()
                            .id_salt("workspace_tree_scroll")
                            .auto_shrink([false, false])
                            .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
                            .show(&mut tree_ui, |ui| {
                                ui.spacing_mut().item_spacing = vec2(0.0, 1.0);
                                for node in &workspace.tree {
                                    tree_rows(ui, node, 0, active_path.as_deref(), workspace, row_w, pal, &mut events);
                                }
                                ui.add_space(10.0);
                            });
                    }
                }
            }
            SidebarTab::OpenDocs => {
                if self.docs.is_empty() {
                    // Empty state for opened docs
                    let mut y = content.top() + 34.0;
                    let cx = content.center().x;
                    let icon_center = pos2(cx, y + 24.0);
                    root.painter().circle_filled(icon_center, 24.0, pal.accent_soft);
                    draw_icon(&root.painter(), Rect::from_center_size(icon_center, vec2(24.0, 24.0)), Icon::NewFile, pal.accent, 1.6);
                    y += 64.0;
                    root.painter().text(pos2(cx, y), Align2::CENTER_CENTER, "还没有打开的文件", font_semibold(13.2), pal.text);
                    y += 22.0;
                    root.painter().text(pos2(cx, y), Align2::CENTER_CENTER, "新建或打开一个文件开始编辑。", font_regular(11.8), pal.muted);
                    y += 26.0;
                    let btn = Rect::from_center_size(pos2(cx, y + 15.0), vec2(132.0, 30.0));
                    let mut bui = root.new_child(UiBuilder::new().max_rect(btn).layout(Layout::left_to_right(Align::Center)));
                    if text_button_sized(&mut bui, "新建文件", 132.0, ButtonKind::Primary, true, pal).clicked() {
                        events.push(SidebarEvent::NewFile);
                    }
                    y += 48.0;
                    let link = Rect::from_center_size(pos2(cx, y + 12.0), vec2(120.0, 26.0));
                    let mut lui = root.new_child(UiBuilder::new().max_rect(link).layout(Layout::left_to_right(Align::Center)));
                    if link_button(&mut lui, Some(Icon::OpenFile), "打开文件", true, pal).clicked() {
                        events.push(SidebarEvent::OpenFileDialog);
                    }
                } else {
                    let list_rect = Rect::from_min_max(content.min + vec2(0.0, 4.0), content.max);
                    let mut list_ui = root.new_child(UiBuilder::new().max_rect(list_rect).layout(Layout::top_down(Align::Min)));
                    let docs = &self.docs;
                    let active = self.active;
                    ScrollArea::vertical()
                        .id_salt("open_docs_scroll")
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
                        .show(&mut list_ui, |ui| {
                            ui.spacing_mut().item_spacing = vec2(0.0, 2.0);
                            ui.add_space(4.0);
                            for (idx, doc) in docs.iter().enumerate() {
                                let (row, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::click());
                                let is_active = active == Some(idx);
                                let hovered = resp.hovered();
                                let painter = ui.painter();
                                let row_inner = Rect::from_min_max(row.min + vec2(4.0, 0.0), pos2(row.right() - 6.0, row.bottom()));
                                if is_active {
                                    painter.rect_filled(row_inner, CornerRadius::same(7), pal.accent_soft);
                                    painter.rect_filled(Rect::from_min_max(pos2(row_inner.left(), row_inner.top() + 8.0), pos2(row_inner.left() + 2.5, row_inner.bottom() - 8.0)), CornerRadius::same(1), pal.accent);
                                } else if hovered {
                                    painter.rect_filled(row_inner, CornerRadius::same(7), pal.card_hover);
                                }
                                let badge_rect = Rect::from_min_size(pos2(row_inner.left() + 10.0, row_inner.top() + 9.0), vec2(18.0, 18.0));
                                draw_badge(painter, badge_rect, doc.language.id, doc.language.badge, pal);
                                let text_x = badge_rect.right() + 9.0;
                                let text_w = (row_inner.right() - text_x - 26.0).max(30.0);
                                let title = truncate_with_ellipsis(ui, &doc.title, font_medium(12.8), text_w);
                                painter.text(pos2(text_x, row_inner.top() + 15.0), Align2::LEFT_CENTER, title, font_medium(12.8), if is_active { pal.text } else { pal.muted });
                                let sub = match &doc.path {
                                    Some(p) => p.parent().map(pretty_path).unwrap_or_default(),
                                    None => "尚未保存的文档".to_owned(),
                                };
                                let sub = truncate_with_ellipsis(ui, &sub, font_regular(10.5), text_w);
                                painter.text(pos2(text_x, row_inner.top() + 32.0), Align2::LEFT_CENTER, sub, font_regular(10.5), pal.faint);
                                let close_rect = Rect::from_center_size(pos2(row_inner.right() - 16.0, row_inner.center().y), vec2(20.0, 20.0));
                                let pointer = ui.input(|i| i.pointer.interact_pos());
                                let over_close = hovered && pointer.map(|p| close_rect.contains(p)).unwrap_or(false);
                                if over_close {
                                    painter.circle_filled(close_rect.center(), 9.5, pal.card_hover);
                                    draw_icon(painter, Rect::from_center_size(close_rect.center(), vec2(12.0, 12.0)), Icon::Close, pal.text, 1.5);
                                } else if doc.is_dirty() {
                                    painter.circle_filled(pos2(row_inner.right() - 16.0, row_inner.center().y), 3.0, pal.accent);
                                } else if hovered {
                                    draw_icon(painter, Rect::from_center_size(close_rect.center(), vec2(12.0, 12.0)), Icon::Close, pal.muted, 1.5);
                                }
                                if resp.clicked() {
                                    if over_close {
                                        events.push(SidebarEvent::CloseDoc(doc.id));
                                    } else {
                                        events.push(SidebarEvent::ActivateDoc(idx));
                                    }
                                }
                                if resp.middle_clicked() {
                                    events.push(SidebarEvent::CloseDoc(doc.id));
                                }
                            }
                            ui.add_space(8.0);
                        });
                }
            }
        }

        // Right border of the panel.
        let painter = root.painter().with_clip_rect(full);
        painter.line_segment(
            [pos2(full.right() - 0.5, full.top()), pos2(full.right() - 0.5, full.bottom())],
            Stroke::new(1.0, pal.border_soft),
        );

        // ---------- Apply collected events
        let ctx = ui.ctx().clone();
        for event in events {
            match event {
                SidebarEvent::Toggle(path) => self.workspace.toggle(&path),
                SidebarEvent::OpenFile(path) => {
                    if let Some(idx) = self.open_path_internal(&path, None, true, false) {
                        self.active = Some(idx);
                        self.docs[idx].pending_selection = Some(crate::document::PendingSelection::caret(0, true, true));
                        self.focus_editor = true;
                        if self.find.open {
                            self.find.mark_dirty(true);
                        }
                    }
                }
                SidebarEvent::ActivateDoc(idx) => self.activate_doc(idx, true),
                SidebarEvent::CloseDoc(id) => self.request_close_tab(id, &ctx),
                SidebarEvent::NewFile => self.execute(Cmd::NewFile, &ctx),
                SidebarEvent::OpenFileDialog => self.open_file_dialog(),
                SidebarEvent::OpenFolderDialog => self.open_folder_dialog(),
                SidebarEvent::OpenDemo => self.open_demo(),
                SidebarEvent::Refresh => {
                    self.refresh_workspace();
                    self.toast("文件树已刷新", ToastKind::Info);
                }
            }
        }
    }

    fn sidebar_empty_explorer(&mut self, ui: &mut Ui, content: Rect, pal: &Palette, events: &mut Vec<SidebarEvent>) {
        let cx = content.center().x;
        let mut y = content.top() + 34.0;
        let icon_center = pos2(cx, y + 28.0);
        ui.painter().circle_filled(icon_center, 28.0, pal.accent_soft);
        draw_icon(&ui.painter(), Rect::from_center_size(icon_center, vec2(27.0, 27.0)), Icon::FolderOpen, pal.accent, 1.6);
        y += 74.0;
        ui.painter().text(pos2(cx, y), Align2::CENTER_CENTER, "打开一个文件夹", font_semibold(13.4), pal.text);
        y += 23.0;
        ui.painter().text(pos2(cx, y), Align2::CENTER_CENTER, "在侧边栏中浏览项目文件结构，", font_regular(11.8), pal.muted);
        y += 18.0;
        ui.painter().text(pos2(cx, y), Align2::CENTER_CENTER, "点击文件即可在新标签页中编辑。", font_regular(11.8), pal.muted);
        y += 28.0;
        let btn_rect = Rect::from_center_size(pos2(cx, y + 15.0), vec2(148.0, 32.0));
        let mut bui = ui.new_child(UiBuilder::new().max_rect(btn_rect).layout(Layout::left_to_right(Align::Center)));
        if text_button_sized(&mut bui, "打开文件夹", 148.0, ButtonKind::Primary, true, pal).clicked() {
            events.push(SidebarEvent::OpenFolderDialog);
        }
        y += 52.0;
        let link_rect = Rect::from_center_size(pos2(cx, y + 13.0), vec2(132.0, 26.0));
        let mut lui = ui.new_child(UiBuilder::new().max_rect(link_rect).layout(Layout::left_to_right(Align::Center)));
        if link_button(&mut lui, Some(Icon::Sparkle), "打开示例项目", true, pal).clicked() {
            events.push(SidebarEvent::OpenDemo);
        }
        // Tiny hint at the bottom of the empty area.
        ui.painter().text(
            pos2(cx, content.bottom() - 24.0),
            Align2::CENTER_CENTER,
            "也可以把文件夹直接拖进窗口",
            font_regular(10.8),
            pal.faint,
        );
    }
}

fn sidebar_tab_button(ui: &mut Ui, label: &str, active: bool, pal: &Palette) -> egui::Response {
    let font = if active { font_medium(12.2) } else { font_regular(12.2) };
    let tw = text_width(ui, label, font.clone());
    let (rect, resp) = ui.allocate_exact_size(vec2(tw + 16.0, 32.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();
    let color = if active {
        pal.text
    } else if hovered {
        pal.text
    } else {
        pal.muted
    };
    painter.text(rect.center() + vec2(0.0, -1.0), Align2::CENTER_CENTER, label, font, color);
    if active {
        let underline = Rect::from_min_size(pos2(rect.left() + 7.0, rect.bottom() - 2.5), vec2(rect.width() - 14.0, 2.0));
        painter.rect_filled(underline, CornerRadius::same(1), pal.accent);
    }
    resp.on_hover_cursor(CursorIcon::PointingHand)
}

#[allow(clippy::too_many_arguments)]
fn tree_rows(
    ui: &mut Ui,
    node: &FileNode,
    depth: usize,
    active_path: Option<&Path>,
    workspace: &crate::app::Workspace,
    row_w: f32,
    pal: &Palette,
    events: &mut Vec<SidebarEvent>,
) {
    let expanded = node.is_dir && workspace.expanded.contains(&node.path.to_string_lossy().into_owned());
    let is_active = !node.is_dir && active_path == Some(node.path.as_path());
    let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 26.0), Sense::click());
    let hovered = resp.hovered();
    let painter = ui.painter();
    let inner = Rect::from_min_max(pos2(rect.left() + 4.0, rect.top()), pos2(rect.right() - 4.0, rect.bottom() - 1.0));
    if is_active {
        painter.rect_filled(inner, CornerRadius::same(6), pal.accent_soft);
    } else if hovered {
        painter.rect_filled(inner, CornerRadius::same(6), pal.card_hover);
    }
    let base_x = inner.left() + 5.0 + depth as f32 * 13.0;
    let cy = inner.center().y;
    if node.is_dir {
        let chevron = Rect::from_center_size(pos2(base_x + 6.0, cy), vec2(14.0, 14.0));
        draw_icon(painter, chevron, if expanded { Icon::ChevronDown } else { Icon::ChevronRight }, pal.faint, 1.6);
        let icon_rect = Rect::from_center_size(pos2(base_x + 23.0, cy), vec2(16.0, 16.0));
        let folder_color = if expanded { crate::icons::language_color("makefile") } else { mix_color(crate::icons::language_color("makefile"), pal.muted, 0.35) };
        draw_icon(painter, icon_rect, if expanded { Icon::FolderOpen } else { Icon::Folder }, folder_color, 1.2);
        let name_x = base_x + 36.0;
        let name = truncate_with_ellipsis(ui, &node.name, font_medium(12.5), (inner.right() - name_x - 6.0).max(20.0));
        painter.text(pos2(name_x, cy + 0.4), Align2::LEFT_CENTER, name, font_medium(12.5), if expanded { pal.text } else { pal.muted });
    } else {
        let badge_rect = Rect::from_min_size(pos2(base_x + 15.0, cy - 8.0), vec2(16.0, 16.0));
        let lang = language::detect_language(Some(&node.path), "");
        draw_badge(painter, badge_rect, lang.id, lang.badge, pal);
        let name_x = base_x + 38.0;
        let name_font = if is_active { font_medium(12.5) } else { font_regular(12.5) };
        let name = truncate_with_ellipsis(ui, &node.name, name_font.clone(), (inner.right() - name_x - 6.0).max(20.0));
        painter.text(
            pos2(name_x, cy + 0.4),
            Align2::LEFT_CENTER,
            name,
            name_font,
            if is_active { pal.accent } else if hovered { pal.text } else { pal.muted },
        );
    }
    if resp.clicked() {
        if node.is_dir {
            events.push(SidebarEvent::Toggle(node.path.clone()));
        } else {
            events.push(SidebarEvent::OpenFile(node.path.clone()));
        }
    }
    if node.is_dir {
        if let Some(children) = &node.children {
            if expanded {
                if let Some(err) = &node.error {
                    let _ = err;
                }
                for child in children {
                    tree_rows(ui, child, depth + 1, active_path, workspace, row_w, pal, events);
                }
            }
        }
    }
}

fn mix_color(a: eframe::egui::Color32, b: eframe::egui::Color32, t: f32) -> eframe::egui::Color32 {
    let t = t.clamp(0.0, 1.0);
    let lerp = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    eframe::egui::Color32::from_rgb(lerp(a.r(), b.r()), lerp(a.g(), b.g()), lerp(a.b(), b.b()))
}

