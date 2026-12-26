//! Floating UI: dropdown menus, modal dialogs, toasts, drag & drop overlay, screenshot harness.

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Area, Color32, CornerRadius, CursorIcon, Id, Label, LayerId,
    Layout, Margin, Order, Painter, Rect, RichText, ScrollArea, Sense, Shadow, Stroke, StrokeKind, Ui,
    UiBuilder,
};

use eframe::egui::scroll_area::ScrollBarVisibility;

use crate::app::{
    App, Cmd, MenuKind, Modal, ShotMode, ToastKind, APP_NAME, APP_VERSION,
};
use crate::encoding::{Encoding, LineEnding};
use crate::icons::{draw_badge, draw_icon, draw_logo, language_color, mix, Icon};
use crate::language;
use crate::search::FileMatch;
use crate::language::LANGUAGES;
use crate::settings::pretty_path;
use crate::theme::{
    font_medium, font_mono, font_regular, font_semibold, Palette, ThemeId,
};
use crate::widgets::{
    chip_button, draw_keycaps_right, icon_button, styled_input, text_button_sized, text_width,
    truncate_with_ellipsis, ButtonKind,
};

struct MenuItem {
    label: String,
    hint: String,
    cmd: Option<Cmd>,
    enabled: bool,
    checked: bool,
    swatch: Option<(Color32, Color32)>,
    danger: bool,
}

impl MenuItem {
    fn new(label: &str, hint: &str, cmd: Cmd) -> Self {
        Self {
            label: label.to_owned(),
            hint: hint.to_owned(),
            cmd: Some(cmd),
            enabled: true,
            checked: false,
            swatch: None,
            danger: false,
        }
    }

    fn with_checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    fn with_enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    fn with_swatch(mut self, fill: Color32, dot: Color32) -> Self {
        self.swatch = Some((fill, dot));
        self
    }
}

enum MenuEntry {
    Item(MenuItem),
    Separator,
    Header(String),
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    let kept: String = s.chars().take(max.saturating_sub(1)).collect();
    format!("{kept}…")
}

fn header(text: &str) -> MenuEntry {
    MenuEntry::Header(text.to_owned())
}

impl App {
    // ------------------------------------------------------------------- menus

    fn build_menu(&self, kind: MenuKind) -> (Vec<MenuEntry>, f32) {
        let pal = self.pal();
        let has_doc = self.active_doc().is_some();
        let doc = self.active_doc();
        let has_sel = doc.map(|d| d.cursor.has_selection()).unwrap_or(false);
        let has_text = doc.map(|d| !d.text.is_empty()).unwrap_or(false);
        let has_matches = self.find.open && !self.find.matches.is_empty() && self.find.error.is_none();
        let mut items: Vec<MenuEntry> = Vec::new();

        match kind {
            MenuKind::File => {
                items.push(MenuEntry::Item(MenuItem::new("新建文件", "⌘N", Cmd::NewFile)));
                items.push(MenuEntry::Item(MenuItem::new("打开文件…", "⌘O", Cmd::OpenFile)));
                items.push(MenuEntry::Item(MenuItem::new("打开文件夹…", "⇧⌘O", Cmd::OpenFolder)));
                items.push(MenuEntry::Item(MenuItem::new("打开示例项目", "DEMO", Cmd::OpenDemo)));
                items.push(MenuEntry::Separator);
                items.push(header("最近打开"));
                if self.settings.recent.is_empty() {
                    let mut it = MenuItem::new("暂无最近文件", "", Cmd::NewFile);
                    it.cmd = None;
                    it.enabled = false;
                    items.push(MenuEntry::Item(it));
                } else {
                    for path_str in self.settings.recent.iter().take(5) {
                        let p = std::path::PathBuf::from(path_str);
                        let name = p
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| path_str.clone());
                        let parent = p
                            .parent()
                            .and_then(|par| par.file_name())
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_else(|| "~".to_owned());
                        let mut it = MenuItem::new(&truncate_chars(&name, 22), &truncate_chars(&parent, 12), Cmd::OpenRecent(path_str.clone()));
                        it.enabled = p.exists();
                        items.push(MenuEntry::Item(it));
                    }
                }
                items.push(MenuEntry::Separator);
                items.push(MenuEntry::Item(MenuItem::new("保存", "⌘S", Cmd::Save).with_enabled(has_doc)));
                items.push(MenuEntry::Item(MenuItem::new("另存为…", "⇧⌘S", Cmd::SaveAs).with_enabled(has_doc)));
                items.push(MenuEntry::Item(MenuItem::new("全部保存", "⌥⌘S", Cmd::SaveAll).with_enabled(has_doc)));
                items.push(MenuEntry::Separator);
                items.push(MenuEntry::Item(MenuItem::new("关闭标签页", "⌘W", Cmd::CloseTab).with_enabled(has_doc)));
                items.push(MenuEntry::Item(MenuItem::new("退出 RustNotepad", "⌘Q", Cmd::Exit)));
                (items, 308.0)
            }
            MenuKind::Edit => {
                items.push(MenuEntry::Item(MenuItem::new("撤销", "⌘Z", Cmd::Undo).with_enabled(has_doc)));
                items.push(MenuEntry::Item(MenuItem::new("重做", "⇧⌘Z", Cmd::Redo).with_enabled(has_doc)));
                items.push(MenuEntry::Separator);
                items.push(MenuEntry::Item(MenuItem::new("剪切", "⌘X", Cmd::Cut).with_enabled(has_sel)));
                items.push(MenuEntry::Item(MenuItem::new("复制", "⌘C", Cmd::Copy).with_enabled(has_sel)));
                items.push(MenuEntry::Item(MenuItem::new("粘贴", "⌘V", Cmd::Paste).with_enabled(has_doc)));
                items.push(MenuEntry::Item(MenuItem::new("全选", "⌘A", Cmd::SelectAll).with_enabled(has_text)));
                items.push(MenuEntry::Separator);
                items.push(MenuEntry::Item(MenuItem::new("复制当前行", "⌘D", Cmd::DuplicateLine).with_enabled(has_doc)));
                items.push(MenuEntry::Item(MenuItem::new("删除当前行", "⇧⌘K", Cmd::DeleteLine).with_enabled(has_doc)));
                items.push(MenuEntry::Item(MenuItem::new("切换行注释", "⌘/", Cmd::ToggleComment).with_enabled(has_doc)));
                items.push(MenuEntry::Separator);
                items.push(MenuEntry::Item(MenuItem::new("查找…", "⌘F", Cmd::Find).with_enabled(has_doc)));
                items.push(MenuEntry::Item(MenuItem::new("替换…", "⌥⌘F", Cmd::Replace).with_enabled(has_doc)));
                items.push(MenuEntry::Item(MenuItem::new("在文件中查找…", "⇧⌘F", Cmd::FindInFiles)));
                items.push(MenuEntry::Item(MenuItem::new("转到行…", "⌘L", Cmd::GoToLine).with_enabled(has_doc)));
                (items, 258.0)
            }
            MenuKind::Search => {
                items.push(MenuEntry::Item(MenuItem::new("查找…", "⌘F", Cmd::Find).with_enabled(has_doc)));
                items.push(MenuEntry::Item(MenuItem::new("替换…", "⌥⌘F", Cmd::Replace).with_enabled(has_doc)));
                items.push(MenuEntry::Item(MenuItem::new("在文件中查找…", "⇧⌘F", Cmd::FindInFiles)));
                items.push(MenuEntry::Separator);
                items.push(MenuEntry::Item(MenuItem::new("查找下一个", "⌘G", Cmd::FindNext).with_enabled(has_doc && (has_matches || !self.find.query.is_empty() || self.find.open))));
                items.push(MenuEntry::Item(MenuItem::new("查找上一个", "⇧⌘G", Cmd::FindPrev).with_enabled(has_doc && (has_matches || !self.find.query.is_empty() || self.find.open))));
                items.push(MenuEntry::Separator);
                items.push(MenuEntry::Item(MenuItem::new("清除查找高亮", "Esc", Cmd::CloseFind).with_enabled(self.find.open)));
                (items, 278.0)
            }
            MenuKind::View => {
                items.push(MenuEntry::Item(MenuItem::new("侧边栏", "⌘B", Cmd::ToggleSidebar).with_checked(self.settings.show_sidebar)));
                items.push(MenuEntry::Item(MenuItem::new("工具栏", "", Cmd::ToggleToolbar).with_checked(self.settings.show_toolbar)));
                items.push(MenuEntry::Item(MenuItem::new("路径导航", "", Cmd::ToggleBreadcrumb).with_checked(self.settings.show_breadcrumb)));
                items.push(MenuEntry::Item(MenuItem::new("自动换行", "", Cmd::ToggleWordWrap).with_checked(self.settings.word_wrap).with_enabled(has_doc)));
                items.push(MenuEntry::Separator);
                items.push(MenuEntry::Item(MenuItem::new("放大", "⌘+", Cmd::ZoomIn)));
                items.push(MenuEntry::Item(MenuItem::new("缩小", "⌘−", Cmd::ZoomOut)));
                items.push(MenuEntry::Item(MenuItem::new("重置缩放", "⌘0", Cmd::ZoomReset)));
                items.push(MenuEntry::Separator);
                items.push(header("编辑器主题"));
                for theme in ThemeId::ALL {
                    let tp = theme.palette();
                    items.push(MenuEntry::Item(
                        MenuItem::new(theme.name(), theme.subtitle(), Cmd::SetTheme(theme))
                            .with_checked(self.theme == theme)
                            .with_swatch(tp.editor_bg, tp.accent),
                    ));
                }
                (items, 268.0)
            }
            MenuKind::Encoding => {
                items.push(header("文件编码 · 保存后生效"));
                for enc in Encoding::ALL {
                    let mut it = MenuItem::new(enc.label(), "", Cmd::SetEncoding(enc)).with_checked(doc.map(|d| d.encoding == enc).unwrap_or(false));
                    it.enabled = has_doc;
                    items.push(MenuEntry::Item(it));
                }
                items.push(MenuEntry::Separator);
                items.push(header("行尾符"));
                for le in LineEnding::ALL {
                    let mut it = MenuItem::new(le.long_label(), "", Cmd::SetLineEnding(le)).with_checked(doc.map(|d| d.line_ending == le).unwrap_or(false));
                    it.enabled = has_doc;
                    items.push(MenuEntry::Item(it));
                }
                (items, 262.0)
            }
            MenuKind::Language => {
                let current = doc.map(|d| d.language.id);
                let auto = MenuItem::new("自动检测", "按扩展名", Cmd::SetLanguage("__auto__".into())).with_enabled(has_doc);
                items.push(MenuEntry::Item(auto));
                items.push(MenuEntry::Separator);
                for lang in LANGUAGES {
                    let dot = language_color(lang.id);
                    items.push(MenuEntry::Item(
                        MenuItem::new(lang.name, "", Cmd::SetLanguage(lang.id.to_owned()))
                            .with_checked(current == Some(lang.id))
                            .with_swatch(mix(pal.editor_bg, dot, 0.16), dot),
                    ));
                }
                (items, 242.0)
            }
            MenuKind::Help => {
                items.push(MenuEntry::Item(MenuItem::new("键盘快捷键", "", Cmd::ShowShortcuts)));
                items.push(MenuEntry::Item(MenuItem::new("打开示例项目", "DEMO", Cmd::OpenDemo)));
                items.push(MenuEntry::Separator);
                let mut about = MenuItem::new("关于 RustNotepad", "", Cmd::ShowAbout);
                about.swatch = Some((pal.accent, pal.logo_end));
                items.push(MenuEntry::Item(about));
                (items, 236.0)
            }
        }
    }

    pub(crate) fn menu_popup(&mut self, ctx: &egui::Context, pal: &Palette) {
        let Some(menu) = self.open_menu.clone() else { return };
        let (entries, width) = self.build_menu(menu.kind);
        let screen = ctx.content_rect();
        let natural_h: f32 = 12.0
            + entries
                .iter()
                .map(|e| match e {
                    MenuEntry::Item(_) => 30.0,
                    MenuEntry::Separator => 9.0,
                    MenuEntry::Header(_) => 27.0,
                })
                .sum::<f32>();
        let total_w = width + 14.0;
        let (x, y, max_h) = if menu.above {
            let desired = natural_h.min((screen.height() - 24.0).max(160.0));
            let px = (menu.anchor.right() - total_w).clamp(8.0, (screen.right() - total_w - 8.0).max(8.0));
            let py = (menu.anchor.top() - 6.0 - (desired + 2.0)).max(8.0);
            (px, py, desired)
        } else {
            let px = menu.anchor.left().min(screen.right() - total_w - 8.0).max(8.0);
            let py = menu.anchor.bottom() + 4.0;
            let mh = (screen.bottom() - py - 14.0).clamp(160.0, 610.0);
            (px, py, mh)
        };
        let mut chosen: Option<Cmd> = None;

        let area = Area::new(Id::unique("rn_menu_popup"))
            .order(Order::Foreground)
            .fixed_pos(pos2(x, y))
            .default_size(vec2(width + 28.0, max_h + 16.0))
            .constrain_to(screen.shrink(6.0))
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(pal.menu_bg)
                    .stroke(Stroke::new(1.0, pal.border))
                    .corner_radius(10)
                    .inner_margin(Margin::same(6))
                    .shadow(Shadow { offset: [0, 12], blur: 32, spread: 0, color: pal.shadow })
                    .show(ui, |ui| {
                        ui.set_width(width);
                        ScrollArea::vertical()
                            .max_height(max_h)
                            .auto_shrink([false, true])
                            .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                                let item_w = width - 2.0;
                                for (idx, entry) in entries.iter().enumerate() {
                                    match entry {
                                        MenuEntry::Separator => {
                                            let (rect, _) = ui.allocate_exact_size(vec2(item_w, 9.0), Sense::hover());
                                            ui.painter().line_segment(
                                                [pos2(rect.left() + 8.0, rect.center().y), pos2(rect.right() - 8.0, rect.center().y)],
                                                Stroke::new(1.0, pal.border_soft),
                                            );
                                        }
                                        MenuEntry::Header(text) => {
                                            let (rect, _) = ui.allocate_exact_size(vec2(item_w, 27.0), Sense::hover());
                                            ui.painter().text(
                                                pos2(rect.left() + 10.0, rect.center().y + 2.0),
                                                Align2::LEFT_CENTER,
                                                text,
                                                font_semibold(10.5),
                                                pal.faint,
                                            );
                                        }
                                        MenuEntry::Item(item) => {
                                            let sense = if item.enabled { Sense::click() } else { Sense::hover() };
                                            let (rect, resp) = ui.allocate_exact_size(vec2(item_w, 30.0), sense);
                                            let hovered = item.enabled && resp.hovered();
                                            let painter = ui.painter();
                                            if hovered {
                                                painter.rect_filled(rect.shrink2(vec2(2.0, 0.0)), CornerRadius::same(6), pal.card_hover);
                                            }
                                            let left = rect.left() + 10.0;
                                            let cy = rect.center().y + 0.4;
                                            if let Some((fill, dot)) = item.swatch {
                                                let sw = Rect::from_min_size(pos2(left, rect.center().y - 7.0), vec2(14.0, 14.0));
                                                painter.rect_filled(sw, CornerRadius::same(4), fill);
                                                painter.rect_stroke(sw, CornerRadius::same(4), Stroke::new(1.0, pal.border), StrokeKind::Inside);
                                                painter.circle_filled(sw.center(), 3.2, dot);
                                                if item.checked {
                                                    let cr = Rect::from_center_size(pos2(rect.right() - 18.0, rect.center().y), vec2(14.0, 15.0));
                                                    draw_icon(painter, cr, Icon::Check, pal.accent, 1.8);
                                                }
                                            } else if item.checked {
                                                let cr = Rect::from_center_size(pos2(left + 7.0, rect.center().y), vec2(14.0, 14.0));
                                                draw_icon(painter, cr, Icon::Check, pal.accent, 1.8);
                                            }
                                            let label_color = if !item.enabled {
                                                crate::widgets::blend_alpha_rgb(pal.muted, 0.42, pal.menu_bg)
                                            } else if item.danger {
                                                pal.danger
                                            } else if item.checked && item.swatch.is_none() {
                                                pal.accent
                                            } else {
                                                pal.text
                                            };
                                            let hint_font = font_regular(11.5);
                                            let swatch_check_w = if item.swatch.is_some() && item.checked { 18.0 } else { 0.0 };
                                            let hint_w = if item.hint.is_empty() { 0.0 } else { text_width(ui, &item.hint, hint_font.clone()) + 14.0 + swatch_check_w };
                                            let label_font = if item.checked && item.swatch.is_none() { font_medium(13.0) } else { font_regular(13.0) };
                                            let max_label_w = (rect.right() - 10.0 - hint_w - (left + 28.0)).max(40.0);
                                            let shown = truncate_with_ellipsis(ui, &item.label, label_font.clone(), max_label_w);
                                            painter.text(pos2(left + 28.0, cy), Align2::LEFT_CENTER, shown, label_font, label_color);
                                            if !item.hint.is_empty() {
                                                painter.text(
                                                    pos2(rect.right() - 12.0 - swatch_check_w, cy),
                                                    Align2::RIGHT_CENTER,
                                                    &item.hint,
                                                    hint_font,
                                                    crate::widgets::blend_alpha_rgb(pal.muted, 0.82, pal.menu_bg),
                                                );
                                            }
                                            if hovered {
                                                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                                                if resp.clicked() {
                                                    if let Some(cmd) = &item.cmd {
                                                        chosen = Some(cmd.clone());
                                                    }
                                                }
                                            }
                                            let _ = idx;
                                        }
                                    }
                                }
                            });
                    });
            });

        let popup_rect = area.response.rect;
        let mut outside_pressed = false;
        if ctx.input(|i| i.pointer.any_pressed()) {
            if let Some(pointer) = ctx.input(|i| i.pointer.interact_pos()) {
                let on_anchor = self.menu_anchors.iter().any(|(_, r)| r.expand(4.0).contains(pointer));
                if !popup_rect.contains(pointer) && !on_anchor {
                    outside_pressed = true;
                }
            }
        }
        if let Some(cmd) = chosen {
            self.open_menu = None;
            self.execute(cmd, ctx);
        } else if outside_pressed {
            self.open_menu = None;
        }
    }

    // ------------------------------------------------------------------ toasts

    pub(crate) fn draw_toasts(&mut self, ctx: &egui::Context, pal: &Palette) {
        let now = self.now;
        self.toasts.retain(|t| {
            let life = if t.kind == ToastKind::Error { 4.2 } else { 2.8 };
            now - t.born < life + 0.32
        });
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint();
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("rn_toasts")));
        let mut y = screen.bottom() - 28.0 - 14.0;
        let visible: Vec<_> = self.toasts.iter().rev().take(3).cloned().collect();
        let text_font = font_medium(12.3);
        for toast in visible {
            let age = ((now - toast.born).max(0.0)) as f32;
            let life: f32 = if toast.kind == ToastKind::Error { 4.2 } else { 2.8 };
            let fade_in = (age / 0.16).clamp(0.0, 1.0);
            let fade_out = if age > life { (1.0 - (age - life) / 0.30).clamp(0.0, 1.0) } else { 1.0 };
            let alpha = (fade_in * fade_out).clamp(0.0, 1.0);
            if alpha <= 0.01 {
                continue;
            }
            let slide = (1.0 - fade_in) * 10.0;
            let tw = ctx_text_width(ctx, &toast.message, text_font.clone());
            let w = (tw + 58.0).clamp(190.0, 560.0);
            let h = 40.0;
            let rect = Rect::from_min_size(pos2(screen.right() - 18.0 - w, y - h + slide), vec2(w, h));
            let surface = if pal.dark { mix(pal.panel_card, pal.card_hover, 0.35) } else { pal.panel_card };
            painter.add(
                Shadow { offset: [0, 8], blur: 24, spread: 0, color: fade_color(pal.shadow, alpha) }
                    .as_shape(rect, 10.0),
            );
            painter.rect_filled(rect, CornerRadius::same(10), fade_color(surface, alpha));
            painter.rect_stroke(rect, CornerRadius::same(10), Stroke::new(1.0, fade_color(pal.border, alpha)), StrokeKind::Inside);
            let (icon, color) = match toast.kind {
                ToastKind::Success => (Icon::Check, pal.success),
                ToastKind::Error => (Icon::Info, pal.danger),
                ToastKind::Info => (Icon::Info, pal.accent),
            };
            let icon_bg = Rect::from_center_size(pos2(rect.left() + 21.0, rect.center().y), vec2(20.0, 20.0));
            painter.circle_filled(icon_bg.center(), 10.0, fade_color(crate::widgets::blend_alpha_rgb(color, 0.18, surface), alpha));
            draw_icon(&painter, Rect::from_center_size(icon_bg.center(), vec2(13.0, 13.0)), icon, fade_color(color, alpha), 1.7);
            let shown = truncate_with_ellipsis_ctx(ctx, &toast.message, text_font.clone(), w - 54.0);
            painter.text(
                pos2(rect.left() + 38.0, rect.center().y + 0.4),
                Align2::LEFT_CENTER,
                shown,
                text_font.clone(),
                fade_color(pal.text, alpha),
            );
            y -= h + 8.0;
        }
    }

    // ------------------------------------------------------------------ modals

    pub(crate) fn handle_modal_keys(&mut self, ctx: &egui::Context) {
        if self.modal == Modal::None {
            return;
        }
        use egui::{Key, Modifiers};
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            self.modal = Modal::None;
            self.focus_editor = true;
        }
    }

    pub(crate) fn draw_modals(&mut self, ctx: &egui::Context, pal: &Palette) {
        let modal = self.modal.clone();
        if modal == Modal::None {
            return;
        }
        let screen = ctx.content_rect();

        match modal {
            Modal::None => {}
            Modal::ConfirmClose { exit, doc_ids } => {
                let entries: Vec<(String, String, &'static str, &'static str)> = doc_ids
                    .iter()
                    .filter_map(|id| self.docs.iter().find(|d| d.id == *id))
                    .map(|d| {
                        (
                            d.title.clone(),
                            d.path.as_ref().map(|p| pretty_path(p)).unwrap_or_else(|| "尚未保存的文档".to_owned()),
                            d.language.id,
                            d.language.badge,
                        )
                    })
                    .collect();
                let shown = entries.len().min(4);
                let extra = entries.len().saturating_sub(4);
                let card_w = 486.0;
                let card_h = 212.0 + shown as f32 * 32.0 + if extra > 0 { 22.0 } else { 0.0 };
                let card = Rect::from_center_size(screen.center(), vec2(card_w, card_h));
                let mut action: Option<u8> = None;
                let mut _backdrop = false;
                Area::new(Id::unique("rn_modal_layer"))
                    .order(Order::Foreground)
                    .fixed_pos(screen.min)
                    .show(ctx, |ui| {
                        let (full, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                        ui.painter().rect_filled(full, CornerRadius::ZERO, pal.overlay);
                        if resp.clicked() {
                            _backdrop = true;
                        }
                        paint_card(ui, card, pal);
                        let x0 = card.left() + 26.0;
                        let mut y = card.top() + 24.0;
                        let title = if exit { "保存更改并退出？" } else { "保存更改？" };
                        ui.painter().text(pos2(x0, y), Align2::LEFT_TOP, title, font_semibold(17.5), pal.text);
                        y += 31.0;
                        ui.painter().text(
                            pos2(x0, y),
                            Align2::LEFT_TOP,
                            "以下文件包含尚未保存的更改，关闭前是否保存？",
                            font_regular(12.5),
                            pal.muted,
                        );
                        y += 25.0;
                        for (i, (name, path, lang_id, badge)) in entries.iter().take(4).enumerate() {
                            let row = Rect::from_min_size(pos2(x0, y + i as f32 * 32.0), vec2(card_w - 52.0, 29.0));
                            let row_bg = if pal.dark { pal.panel_card } else { pal.card_hover };
                            ui.painter().rect_filled(row, CornerRadius::same(7), row_bg);
                            let badge_rect = Rect::from_min_size(pos2(row.left() + 8.0, row.center().y - 8.5), vec2(17.0, 17.0));
                            draw_badge(ui.painter(), badge_rect, lang_id, badge, pal);
                            ui.painter().text(
                                pos2(badge_rect.right() + 8.0, row.center().y + 0.4),
                                Align2::LEFT_CENTER,
                                truncate_chars(name, 26),
                                font_medium(12.8),
                                pal.text,
                            );
                            let shown_path = truncate_with_ellipsis(ui, path, font_regular(11.0), 210.0);
                            ui.painter().text(
                                pos2(row.right() - 10.0, row.center().y + 0.4),
                                Align2::RIGHT_CENTER,
                                shown_path,
                                font_regular(11.0),
                                pal.faint,
                            );
                        }
                        if extra > 0 {
                            ui.painter().text(
                                pos2(x0 + 4.0, y + shown as f32 * 32.0 + 2.0),
                                Align2::LEFT_TOP,
                                format!("以及另外 {extra} 个文件"),
                                font_regular(11.5),
                                pal.muted,
                            );
                        }
                        let bar_h = 30.0;
                        let bar = Rect::from_min_size(pos2(x0, card.bottom() - 24.0 - bar_h), vec2(card_w - 52.0, bar_h));
                        let mut bui = ui.new_child(UiBuilder::new().max_rect(bar).layout(Layout::right_to_left(Align::Center)));
                        bui.spacing_mut().item_spacing.x = 8.0;
                        let save_label = if exit { "全部保存" } else { "保存" };
                        if text_button_sized(&mut bui, save_label, 94.0, ButtonKind::Primary, true, pal).clicked() {
                            action = Some(2);
                        }
                        if text_button_sized(&mut bui, "不保存", 76.0, ButtonKind::Danger, true, pal).clicked() {
                            action = Some(1);
                        }
                        if text_button_sized(&mut bui, "取消", 66.0, ButtonKind::Ghost, true, pal).clicked() {
                            action = Some(0);
                        }
                    });
                match action {
                    Some(0) => {
                        self.modal = Modal::None;
                        self.focus_editor = true;
                    }
                    Some(1) => self.discard_and_close(ctx, exit, &doc_ids),
                    Some(2) => self.confirm_save_and_close(ctx, exit, &doc_ids),
                    _ => {}
                }
            }
            Modal::GoToLine { input, error, focus } => {
                let doc = self.active_doc();
                let total_lines = doc.map(|d| d.line_count()).unwrap_or(1);
                let cur_line = doc.map(|d| d.cursor.line).unwrap_or(1);
                let cur_col = doc.map(|d| d.cursor.col).unwrap_or(1);
                let card_w = 472.0;
                let card_h = 252.0;
                let card = Rect::from_center_size(screen.center(), vec2(card_w, card_h));
                let mut input = input;
                let mut error = error;
                let mut request_focus = focus;
                let mut action: u8 = 0; // 0 stay, 1 submit, 2 cancel
                let mut _backdrop = false;
                Area::new(Id::unique("rn_modal_layer"))
                    .order(Order::Foreground)
                    .fixed_pos(screen.min)
                    .show(ctx, |ui| {
                        let (full, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                        ui.painter().rect_filled(full, CornerRadius::ZERO, pal.overlay);
                        if resp.clicked() {
                            _backdrop = true;
                        }
                        paint_card(ui, card, pal);
                        let x0 = card.left() + 26.0;
                        let content_w = card_w - 52.0;
                        let mut y = card.top() + 24.0;
                        ui.painter().text(pos2(x0, y), Align2::LEFT_TOP, "转到位置", font_semibold(17.5), pal.text);
                        y += 30.0;
                        ui.painter().text(
                            pos2(x0, y),
                            Align2::LEFT_TOP,
                            format!("当前第 {cur_line} 行，第 {cur_col} 列 · 共 {total_lines} 行"),
                            font_regular(12.5),
                            pal.muted,
                        );
                        y += 24.0;
                        let input_rect = Rect::from_min_size(pos2(x0, y), vec2(content_w, 34.0));
                        let mut iui = ui.new_child(UiBuilder::new().max_rect(input_rect).layout(Layout::left_to_right(Align::Center)));
                        let res = styled_input(
                            &mut iui,
                            Id::unique("rn_goto_input"),
                            &mut input,
                            "输入行号、行:列、百分比或相对行，如 42、42:8、50%、+10",
                            content_w,
                            34.0,
                            14.0,
                            pal,
                            request_focus,
                        );
                        if request_focus {
                            request_focus = false;
                        }
                        if res.changed {
                            error = None;
                        }
                        if res.enter {
                            action = 1;
                        }
                        y += 40.0;
                        if let Some(err) = &error {
                            let shown = truncate_with_ellipsis(ui, err, font_regular(11.5), content_w - 4.0);
                            ui.painter().text(pos2(x0 + 2.0, y), Align2::LEFT_TOP, shown, font_regular(11.5), pal.danger);
                        } else {
                            ui.painter().text(
                                pos2(x0 + 2.0, y),
                                Align2::LEFT_TOP,
                                "行号 42 · 行:列 42:8 · 当前行列 :12",
                                font_regular(11.5),
                                pal.faint,
                            );
                            ui.painter().text(
                                pos2(x0 + 2.0, y + 19.0),
                                Align2::LEFT_TOP,
                                "百分比 50% · 相对行 +10 / -5（以上均可追加 :列）",
                                font_regular(11.5),
                                pal.faint,
                            );
                        }
                        let bar = Rect::from_min_size(pos2(x0, card.bottom() - 24.0 - 30.0), vec2(content_w, 30.0));
                        let mut bui = ui.new_child(UiBuilder::new().max_rect(bar).layout(Layout::right_to_left(Align::Center)));
                        bui.spacing_mut().item_spacing.x = 8.0;
                        if text_button_sized(&mut bui, "跳转", 72.0, ButtonKind::Primary, true, pal).clicked() {
                            action = 1;
                        }
                        if text_button_sized(&mut bui, "取消", 66.0, ButtonKind::Ghost, true, pal).clicked() {
                            action = 2;
                        }
                        ui.painter().text(
                            pos2(bar.left() + 2.0, bar.center().y + 0.4),
                            Align2::LEFT_CENTER,
                            "Enter 跳转 · Esc 取消",
                            font_regular(11.0),
                            pal.faint,
                        );
                    });
                match action {
                    1 => self.submit_goto(&input),
                    2 => {
                        self.modal = Modal::None;
                        self.focus_editor = true;
                    }
                    _ => {
                        self.modal = Modal::GoToLine { input, error, focus: false };
                    }
                }
            }
            Modal::FindInFiles => {
                self.draw_find_in_files(ctx, pal, screen);
            }
            Modal::About => {
                let card_w = 512.0;
                let card_h = 372.0;
                let card = Rect::from_center_size(screen.center(), vec2(card_w, card_h));
                let mut close = false;
                Area::new(Id::unique("rn_modal_layer"))
                    .order(Order::Foreground)
                    .fixed_pos(screen.min)
                    .show(ctx, |ui| {
                        let (full, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                        ui.painter().rect_filled(full, CornerRadius::ZERO, pal.overlay);
                        if resp.clicked() {
                            close = true;
                        }
                        paint_card(ui, card, pal);
                        let x0 = card.left() + 26.0;
                        let logo = Rect::from_min_size(pos2(x0, card.top() + 24.0), vec2(56.0, 56.0));
                        draw_logo(ui.painter(), logo, pal);
                        ui.painter().text(pos2(logo.right() + 14.0, logo.top() + 2.0), Align2::LEFT_TOP, APP_NAME, font_semibold(23.0), pal.text);
                        ui.painter().text(
                            pos2(logo.right() + 14.0, logo.top() + 35.0),
                            Align2::LEFT_TOP,
                            format!("版本 {APP_VERSION}  ·  MIT License  ·  用 Rust 重写 Notepad++"),
                            font_regular(12.0),
                            pal.muted,
                        );
                        let para = "一个从零构建的现代桌面文本编辑器：保留 Notepad++ 的顺手与直接，换上全新的原生界面、syntect 语法高亮、查找替换、多编码支持与可靠的会话恢复。";
                        let para_rect = Rect::from_min_size(pos2(x0, logo.bottom() + 16.0), vec2(card_w - 52.0, 54.0));
                        let mut pui = ui.new_child(UiBuilder::new().max_rect(para_rect).layout(Layout::top_down(Align::Min)));
                        pui.add(Label::new(RichText::new(para).font(font_regular(13.0)).color(pal.muted)).wrap());
                        let features = [
                            ("原生性能", "单二进制 · 无 Electron · 秒开"),
                            ("语法高亮", "40+ 语言 · 4 套明暗主题"),
                            ("顺手的查找", "正则 · 全词 · 捕获组替换"),
                            ("全能编码", "UTF-8/16 · GB18030 · CRLF"),
                            ("多标签工作区", "文件夹树 · 快速跳转 · 状态栏"),
                            ("会话恢复", "标签页、光标与工作区自动还原"),
                        ];
                        let grid_top = logo.bottom() + 82.0;
                        let col_w = (card_w - 52.0 - 12.0) / 2.0;
                        for (i, (title, desc)) in features.iter().enumerate() {
                            let col = i % 2;
                            let row = i / 2;
                            let r = Rect::from_min_size(pos2(x0 + col as f32 * (col_w + 12.0), grid_top + row as f32 * 36.0), vec2(col_w, 32.0));
                            let bg = if pal.dark { pal.panel_card } else { pal.card_hover };
                            ui.painter().rect_filled(r, CornerRadius::same(8), bg);
                            ui.painter().circle_filled(pos2(r.left() + 14.0, r.center().y), 3.0, pal.accent);
                            ui.painter().text(pos2(r.left() + 25.0, r.center().y - 6.0), Align2::LEFT_CENTER, *title, font_medium(12.0), pal.text);
                            ui.painter().text(pos2(r.left() + 25.0, r.center().y + 8.0), Align2::LEFT_CENTER, *desc, font_regular(10.3), pal.muted);
                        }
                        let bar = Rect::from_min_size(pos2(x0, card.bottom() - 24.0 - 30.0), vec2(card_w - 52.0, 30.0));
                        let mut bui = ui.new_child(UiBuilder::new().max_rect(bar).layout(Layout::right_to_left(Align::Center)));
                        bui.spacing_mut().item_spacing.x = 8.0;
                        if text_button_sized(&mut bui, "好的", 78.0, ButtonKind::Primary, true, pal).clicked() {
                            close = true;
                        }
                        ui.painter().text(
                            pos2(bar.left() + 2.0, bar.center().y + 0.4),
                            Align2::LEFT_CENTER,
                            "Built with Rust · egui · syntect",
                            font_regular(11.3),
                            pal.faint,
                        );
                    });
                if close {
                    self.modal = Modal::None;
                    self.focus_editor = true;
                }
            }
            Modal::Shortcuts => {
                let card_w = 650.0;
                let card_h = 538.0;
                let card = Rect::from_center_size(screen.center(), vec2(card_w, card_h));
                let mut close = false;
                Area::new(Id::unique("rn_modal_layer"))
                    .order(Order::Foreground)
                    .fixed_pos(screen.min)
                    .show(ctx, |ui| {
                        let (full, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                        ui.painter().rect_filled(full, CornerRadius::ZERO, pal.overlay);
                        if resp.clicked() {
                            close = true;
                        }
                        paint_card(ui, card, pal);
                        let painter = ui.painter();
                        let x0 = card.left() + 26.0;
                        let mut y = card.top() + 24.0;
                        painter.text(pos2(x0, y), Align2::LEFT_TOP, "键盘快捷键", font_semibold(17.5), pal.text);
                        y += 30.0;
                        painter.text(pos2(x0, y), Align2::LEFT_TOP, "常用操作一览。macOS 使用 ⌘，Windows / Linux 对应 Ctrl。", font_regular(12.2), pal.muted);
                        y += 30.0;
                        let col_gap = 28.0;
                        let col_w = (card_w - 52.0 - col_gap) / 2.0;
                        let left_groups: &[(&str, &[(&str, &str)])] = &[
                            ("文件", &[("新建文件", "⌘N"), ("打开文件", "⌘O"), ("保存", "⌘S"), ("另存为", "⇧⌘S"), ("全部保存", "⌥⌘S"), ("关闭标签页", "⌘W")]),
                            ("编辑", &[("撤销", "⌘Z"), ("重做", "⇧⌘Z"), ("查找", "⌘F"), ("替换", "⌥⌘F"), ("转到行", "⌘L"), ("复制当前行", "⌘D"), ("切换行注释", "⌘/")]),
                        ];
                        let right_groups: &[(&str, &[(&str, &str)])] = &[
                            ("搜索", &[("在文件中查找", "⇧⌘F"), ("查找下一个", "⌘G"), ("查找上一个", "⇧⌘G"), ("关闭查找", "Esc")]),
                            ("视图", &[("切换侧边栏", "⌘B"), ("放大", "⌘+"), ("缩小", "⌘-"), ("重置缩放", "⌘0")]),
                            ("文本", &[("剪切", "⌘X"), ("复制", "⌘C"), ("粘贴", "⌘V"), ("全选", "⌘A")]),
                        ];
                        let draw_groups = |groups: &[(&str, &[(&str, &str)])], col_x: f32, start_y: f32| {
                            let mut cy = start_y;
                            for (group, rows) in groups {
                                painter.text(pos2(col_x, cy), Align2::LEFT_TOP, *group, font_semibold(11.0), pal.accent);
                                cy += 24.0;
                                for (label, key) in rows.iter() {
                                    painter.text(pos2(col_x, cy + 11.0), Align2::LEFT_CENTER, *label, font_regular(12.5), pal.text);
                                    draw_keycaps_right(painter, col_x + col_w, cy + 11.0, &[key], pal);
                                    cy += 23.0;
                                }
                                cy += 6.0;
                            }
                        };
                        draw_groups(left_groups, x0, y);
                        draw_groups(right_groups, x0 + col_w + col_gap, y);
                        let bar = Rect::from_min_size(pos2(x0, card.bottom() - 24.0 - 30.0), vec2(card_w - 52.0, 30.0));
                        let mut bui = ui.new_child(UiBuilder::new().max_rect(bar).layout(Layout::right_to_left(Align::Center)));
                        bui.spacing_mut().item_spacing.x = 8.0;
                        if text_button_sized(&mut bui, "关闭", 78.0, ButtonKind::Primary, true, pal).clicked() {
                            close = true;
                        }
                        ui.painter().text(
                            pos2(bar.left() + 2.0, bar.center().y + 0.4),
                            Align2::LEFT_CENTER,
                            "提示：⌥ = Option，⇧ = Shift",
                            font_regular(11.3),
                            pal.faint,
                        );
                    });
                if close {
                    self.modal = Modal::None;
                    self.focus_editor = true;
                }
            }
        }
    }

    // ----------------------------------------------------------- find in files modal

    pub(crate) fn draw_find_in_files(&mut self, ctx: &egui::Context, pal: &Palette, screen: Rect) {
        let workspace_root = self.workspace.root.clone();
        let card_w = 780.0_f32.min(screen.width() - 36.0);
        let card_h = 592.0_f32.min(screen.height() - 36.0);
        let card = Rect::from_center_size(screen.center(), vec2(card_w, card_h));
        let mut close = false;
        let mut start_search = false;
        let mut pick_folder = false;
        let mut use_workspace = false;
        let mut open_result: Option<(std::path::PathBuf, usize, usize, usize)> = None;
        let mut st = std::mem::take(&mut self.find_in_files);

        Area::new(Id::unique("rn_modal_layer"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                let (full, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter().rect_filled(full, CornerRadius::ZERO, pal.overlay);
                if resp.clicked() {
                    close = true;
                }
                paint_card(ui, card, pal);
                let x0 = card.left() + 24.0;
                let content_w = card.width() - 48.0;
                let top = card.top() + 20.0;
                ui.painter().text(pos2(x0, top), Align2::LEFT_TOP, "在文件中查找", font_semibold(17.5), pal.text);
                ui.painter().text(
                    pos2(x0 + 122.0, top + 6.0),
                    Align2::LEFT_TOP,
                    "递归搜索文件夹 · 忽略隐藏项与构建目录",
                    font_regular(11.2),
                    pal.faint,
                );
                {
                    let r = Rect::from_min_size(pos2(card.right() - 24.0 - 28.0, top - 3.0), vec2(28.0, 28.0));
                    let mut cui = ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::left_to_right(Align::Center)));
                    if icon_button(&mut cui, Icon::Close, 28.0, 14.0, "关闭 (Esc)", false, true, pal).clicked() {
                        close = true;
                    }
                }

                // ---- Folder row
                let folder_y = card.top() + 50.0;
                let folder_rect = Rect::from_min_size(pos2(x0, folder_y), vec2(content_w, 30.0));
                ui.painter().rect_filled(folder_rect, CornerRadius::same(7), pal.input_bg);
                ui.painter().rect_stroke(folder_rect, CornerRadius::same(7), Stroke::new(1.0, pal.border), StrokeKind::Inside);
                let fi = Rect::from_min_size(pos2(folder_rect.left() + 9.0, folder_rect.center().y - 8.0), vec2(16.0, 16.0));
                draw_icon(ui.painter(), fi, Icon::FolderOpen, pal.muted, 1.45);
                let pick_w = 108.0;
                let ws_w = if workspace_root.is_some() { 88.0 } else { 0.0 };
                let btn_area = pick_w + if ws_w > 0.0 { ws_w + 6.0 } else { 0.0 } + 4.0;
                let folder_text = st
                    .folder
                    .as_ref()
                    .map(|p| pretty_path(p))
                    .unwrap_or_else(|| "未选择文件夹".to_owned());
                let shown_folder = truncate_with_ellipsis(ui, &folder_text, font_mono(11.8), (content_w - 34.0 - btn_area).max(60.0));
                ui.painter().text(
                    pos2(fi.right() + 8.0, folder_rect.center().y + 0.4),
                    Align2::LEFT_CENTER,
                    shown_folder,
                    font_mono(11.8),
                    pal.text,
                );
                {
                    let r = Rect::from_min_size(pos2(folder_rect.right() - btn_area, folder_rect.top()), vec2(btn_area, 30.0));
                    let mut fbtn = ui.new_child(UiBuilder::new().max_rect(r).layout(Layout::right_to_left(Align::Center)));
                    fbtn.spacing_mut().item_spacing.x = 6.0;
                    if text_button_sized(&mut fbtn, "选择文件夹…", pick_w, ButtonKind::Secondary, true, pal).clicked() {
                        pick_folder = true;
                    }
                    if workspace_root.is_some()
                        && text_button_sized(&mut fbtn, "使用工作区", ws_w, ButtonKind::Ghost, true, pal).clicked()
                    {
                        use_workspace = true;
                    }
                }

                // ---- Query row
                let row_y = card.top() + 88.0;
                let search_w = 86.0;
                let srect = Rect::from_min_size(pos2(x0 + content_w - search_w, row_y), vec2(search_w, 30.0));
                {
                    let mut sui = ui.new_child(UiBuilder::new().max_rect(srect).layout(Layout::left_to_right(Align::Center)));
                    let label = if st.running { "搜索中…" } else { "查找" };
                    if text_button_sized(&mut sui, label, search_w, ButtonKind::Primary, !st.running, pal).clicked() {
                        start_search = true;
                    }
                }
                let left_w = (content_w - search_w - 10.0).max(160.0);
                let qrow = Rect::from_min_size(pos2(x0, row_y), vec2(left_w, 30.0));
                {
                    let mut q = ui.new_child(UiBuilder::new().max_rect(qrow).layout(Layout::left_to_right(Align::Center)));
                    q.spacing_mut().item_spacing = vec2(8.0, 0.0);
                    let (ir, _) = q.allocate_exact_size(vec2(16.0, 16.0), Sense::hover());
                    draw_icon(q.painter(), ir, Icon::FindInFiles, pal.faint, 1.5);
                    q.add_space(1.0);
                    let qw = (left_w - 186.0).clamp(140.0, 470.0);
                    let want_focus = st.focus_query;
                    st.focus_query = false;
                    let qres = styled_input(
                        &mut q,
                        Id::unique("rn_fif_query"),
                        &mut st.query,
                        "查找内容…",
                        qw,
                        30.0,
                        13.0,
                        pal,
                        want_focus,
                    );
                    if qres.changed {
                        st.error = None;
                    }
                    if qres.enter {
                        start_search = true;
                    }
                    if chip_button(&mut q, "fif_case", "Aa", st.match_case, "区分大小写", true, pal).clicked() {
                        st.match_case = !st.match_case;
                        st.error = None;
                    }
                    if chip_button(&mut q, "fif_word", "W", st.whole_word, "全词匹配", true, pal).clicked() {
                        st.whole_word = !st.whole_word;
                        st.error = None;
                    }
                    if chip_button(&mut q, "fif_regex", ".*", st.use_regex, "正则表达式", true, pal).clicked() {
                        st.use_regex = !st.use_regex;
                        if st.use_regex {
                            st.escape_mode = false;
                        }
                        st.error = None;
                    }
                    if chip_button(&mut q, "fif_escape", "\\n", st.escape_mode, "扩展转义：\\n \\t \\xHH \\uXXXX", true, pal).clicked() {
                        st.escape_mode = !st.escape_mode;
                        if st.escape_mode {
                            st.use_regex = false;
                        }
                        st.error = None;
                    }
                }

                // ---- Filter row
                let filter_y = card.top() + 126.0;
                ui.painter().text(pos2(x0 + 1.0, filter_y + 14.5), Align2::LEFT_CENTER, "文件", font_regular(11.5), pal.muted);
                let filter_w = 300.0_f32.min(content_w * 0.46).max(160.0);
                let filter_rect = Rect::from_min_size(pos2(x0 + 32.0, filter_y), vec2(filter_w, 28.0));
                {
                    let mut fui = ui.new_child(UiBuilder::new().max_rect(filter_rect).layout(Layout::left_to_right(Align::Center)));
                    let want_focus = st.focus_filter;
                    st.focus_filter = false;
                    let fres = styled_input(
                        &mut fui,
                        Id::unique("rn_fif_filter"),
                        &mut st.filter,
                        "如 *.rs, *.toml, *.md",
                        filter_w,
                        28.0,
                        12.5,
                        pal,
                        want_focus,
                    );
                    if fres.changed {
                        st.error = None;
                    }
                    if fres.enter {
                        start_search = true;
                    }
                }
                ui.painter().text(
                    pos2(filter_rect.right() + 10.0, filter_y + 14.5),
                    Align2::LEFT_CENTER,
                    "仅在这些文件中查找（逗号或空格分隔，留空 = 全部）",
                    font_regular(11.0),
                    pal.faint,
                );

                // ---- Status line
                let status_y = card.top() + 162.0;
                if let Some(err) = &st.error {
                    let shown = truncate_with_ellipsis(ui, err, font_regular(11.5), content_w - 4.0);
                    ui.painter().text(pos2(x0 + 2.0, status_y), Align2::LEFT_TOP, shown, font_regular(11.5), pal.danger);
                } else if st.running {
                    ui.painter().text(pos2(x0 + 2.0, status_y), Align2::LEFT_TOP, "正在搜索…", font_regular(11.5), pal.muted);
                } else if st.has_searched {
                    let mut summary = format!(
                        "在 {} 个文件中找到 {} 处匹配（{} 个文件）",
                        st.files_scanned,
                        st.results.len(),
                        st.files_matched
                    );
                    if st.truncated {
                        summary.push_str(" · 结果已截断，请缩小范围");
                    }
                    if st.skipped_large > 0 {
                        summary.push_str(&format!(" · 跳过 {} 个大文件", st.skipped_large));
                    }
                    let shown = truncate_with_ellipsis(ui, &summary, font_medium(11.5), content_w - 4.0);
                    let color = if st.results.is_empty() { pal.muted } else { pal.accent };
                    ui.painter().text(pos2(x0 + 2.0, status_y), Align2::LEFT_TOP, shown, font_medium(11.5), color);
                } else {
                    ui.painter().text(
                        pos2(x0 + 2.0, status_y),
                        Align2::LEFT_TOP,
                        "支持区分大小写、全词、正则、扩展转义与文件名过滤；点击结果可直接跳转。",
                        font_regular(11.2),
                        pal.faint,
                    );
                }

                // ---- Results
                let results_top = card.top() + 182.0;
                let footer_top = card.bottom() - 54.0;
                let results_rect = Rect::from_min_size(
                    pos2(x0, results_top),
                    vec2(content_w, (footer_top - 12.0 - results_top).max(80.0)),
                );
                ui.painter().rect_filled(
                    results_rect,
                    CornerRadius::same(9),
                    if pal.dark { pal.editor_bg } else { pal.input_bg },
                );
                ui.painter().rect_stroke(
                    results_rect,
                    CornerRadius::same(9),
                    Stroke::new(1.0, pal.border_soft),
                    StrokeKind::Inside,
                );
                if st.running {
                    ui.painter().text(results_rect.center(), Align2::CENTER_CENTER, "正在扫描文件…", font_regular(12.0), pal.muted);
                } else if st.results.is_empty() {
                    if st.has_searched && st.error.is_none() {
                        ui.painter().text(
                            pos2(results_rect.center().x, results_rect.center().y - 8.0),
                            Align2::CENTER_CENTER,
                            "没有找到匹配",
                            font_medium(13.0),
                            pal.muted,
                        );
                        ui.painter().text(
                            pos2(results_rect.center().x, results_rect.center().y + 14.0),
                            Align2::CENTER_CENTER,
                            "试试更换关键词、关闭大小写限制或调整文件过滤",
                            font_regular(11.3),
                            pal.faint,
                        );
                    } else {
                        ui.painter().text(
                            pos2(results_rect.center().x, results_rect.center().y - 8.0),
                            Align2::CENTER_CENTER,
                            "输入关键词后按 Enter 或点击「查找」",
                            font_regular(12.0),
                            pal.muted,
                        );
                        ui.painter().text(
                            pos2(results_rect.center().x, results_rect.center().y + 14.0),
                            Align2::CENTER_CENTER,
                            "结果按文件分组显示，点击任意一行即可打开对应位置",
                            font_regular(11.2),
                            pal.faint,
                        );
                    }
                } else {
                    let mut rui = ui.new_child(
                        UiBuilder::new()
                            .max_rect(results_rect.shrink(4.0))
                            .layout(Layout::top_down(Align::Min)),
                    );
                    ScrollArea::vertical()
                        .id_salt("rn_fif_results")
                        .auto_shrink([false, false])
                        .scroll_bar_visibility(ScrollBarVisibility::VisibleWhenNeeded)
                        .show(&mut rui, |ui| {
                            let row_w = ui.available_width();
                            let mut last_path: Option<std::path::PathBuf> = None;
                            for (idx, m) in st.results.iter().enumerate() {
                                if last_path.as_deref() != Some(m.path.as_path()) {
                                    last_path = Some(m.path.clone());
                                    let (hrect, _) = ui.allocate_exact_size(vec2(row_w, 26.0), Sense::hover());
                                    let p = ui.painter();
                                    let badge = Rect::from_min_size(pos2(hrect.left() + 8.0, hrect.center().y - 8.0), vec2(16.0, 16.0));
                                    let lang = language::detect_language(Some(&m.path), "");
                                    draw_badge(p, badge, lang.id, lang.badge, pal);
                                    let name = m
                                        .path
                                        .file_name()
                                        .map(|n| n.to_string_lossy().into_owned())
                                        .unwrap_or_else(|| m.path.to_string_lossy().into_owned());
                                    let name_font = font_medium(12.2);
                                    let parent = m.path.parent().map(pretty_path).unwrap_or_default();
                                    let parent_font = font_regular(10.3);
                                    let parent_avail = (row_w * 0.45).min(text_width(ui, &parent, parent_font.clone()));
                                    let shown_parent = truncate_with_ellipsis(ui, &parent, parent_font.clone(), parent_avail.max(40.0));
                                    let parent_w = text_width(ui, &shown_parent, parent_font.clone());
                                    let name_max = (row_w - 8.0 - 24.0 - 7.0 - parent_w - 18.0).max(60.0);
                                    let shown_name = truncate_with_ellipsis(ui, &name, name_font.clone(), name_max);
                                    p.text(pos2(badge.right() + 7.0, hrect.center().y + 0.4), Align2::LEFT_CENTER, shown_name, name_font, pal.text);
                                    p.text(pos2(hrect.right() - 10.0, hrect.center().y + 0.4), Align2::RIGHT_CENTER, shown_parent, parent_font, pal.faint);
                                    p.line_segment(
                                        [pos2(hrect.left() + 8.0, hrect.bottom() - 0.5), pos2(hrect.right() - 8.0, hrect.bottom() - 0.5)],
                                        Stroke::new(1.0, pal.border_soft),
                                    );
                                }
                                let (rect, resp) = ui.allocate_exact_size(vec2(row_w, 25.0), Sense::click());
                                if resp.hovered() {
                                    ui.painter().rect_filled(rect, CornerRadius::same(5), pal.card_hover);
                                }
                                draw_fif_preview(ui.painter(), ui, rect, m, pal);
                                let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
                                if resp.clicked() {
                                    open_result = Some((m.path.clone(), m.line, m.col, m.len));
                                }
                                let _ = idx;
                            }
                            ui.add_space(8.0);
                        });
                }

                // ---- Footer
                let bar = Rect::from_min_size(pos2(x0, card.bottom() - 24.0 - 30.0), vec2(content_w, 30.0));
                let mut bui = ui.new_child(UiBuilder::new().max_rect(bar).layout(Layout::right_to_left(Align::Center)));
                bui.spacing_mut().item_spacing.x = 8.0;
                if text_button_sized(&mut bui, "关闭", 78.0, ButtonKind::Secondary, true, pal).clicked() {
                    close = true;
                }
                ui.painter().text(
                    pos2(bar.left() + 2.0, bar.center().y + 0.4),
                    Align2::LEFT_CENTER,
                    "Enter 搜索 · Esc 关闭",
                    font_regular(11.0),
                    pal.faint,
                );
            });

        if pick_folder {
            let start_dir = st.folder.clone().or_else(|| workspace_root.clone());
            let mut dlg = rfd::FileDialog::new().set_title("选择查找文件夹");
            if let Some(dir) = start_dir {
                if dir.is_dir() {
                    dlg = dlg.set_directory(dir);
                }
            }
            if let Some(picked) = dlg.pick_folder() {
                st.folder = Some(picked);
                st.error = None;
            }
        }
        if use_workspace {
            if let Some(root) = workspace_root.clone() {
                st.folder = Some(root);
                st.error = None;
            }
        }
        if start_search {
            let _ = st.start(ctx);
        }
        if close {
            self.find_in_files = st;
            self.modal = Modal::None;
            self.focus_editor = true;
            return;
        }
        self.find_in_files = st;
        if let Some((path, line, col0, len)) = open_result {
            self.open_find_in_files_result(ctx, &path, line, col0, len);
        }
    }

    // ------------------------------------------------------------- drop overlay

    pub(crate) fn draw_drop_overlay(&mut self, ctx: &egui::Context, pal: &Palette) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering {
            return;
        }
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(LayerId::new(Order::Tooltip, Id::unique("rn_drop_overlay")));
        painter.rect_filled(screen, CornerRadius::ZERO, fade_color(pal.overlay, 0.86));
        let card = Rect::from_center_size(screen.center(), vec2(380.0, 156.0));
        painter.add(Shadow { offset: [0, 16], blur: 44, spread: 0, color: pal.shadow }.as_shape(card, 16.0));
        painter.rect_filled(card, CornerRadius::same(16), pal.menu_bg);
        painter.rect_stroke(card, CornerRadius::same(16), Stroke::new(1.5, pal.accent), StrokeKind::Inside);
        let icon_center = pos2(card.center().x, card.top() + 48.0);
        painter.circle_filled(icon_center, 25.0, pal.accent_soft);
        draw_icon(&painter, Rect::from_center_size(icon_center, vec2(26.0, 26.0)), Icon::OpenFile, pal.accent, 1.7);
        painter.text(pos2(card.center().x, card.top() + 94.0), Align2::CENTER_CENTER, "松开以打开", font_semibold(16.0), pal.text);
        painter.text(
            pos2(card.center().x, card.top() + 120.0),
            Align2::CENTER_CENTER,
            "支持同时拖入多个文件或文件夹",
            font_regular(12.0),
            pal.muted,
        );
    }

    // ------------------------------------------------------------ screenshot mode

    pub(crate) fn apply_shot_mode(&mut self, ctx: &egui::Context) {
        let Some(mode) = self.shot.as_ref().map(|s| s.mode) else { return };
        match mode {
            ShotMode::Default => {}
            ShotMode::Light => self.set_theme(ctx, ThemeId::Paper),
            ShotMode::SolarizedDark => self.set_theme(ctx, ThemeId::SolarizedDark),
            ShotMode::SolarizedLight => self.set_theme(ctx, ThemeId::SolarizedLight),
            ShotMode::Wrap => {
                self.settings.word_wrap = true;
                if let Some(idx) = self.active {
                    let caret = self.docs[idx].cursor.cursor_char;
                    self.docs[idx].pending_scroll = Some(caret);
                }
            }
            ShotMode::Find | ShotMode::Replace => {
                // Make sure the editor does not steal focus from the find field on startup.
                self.focus_editor = false;
                if let Some(doc) = self.active_doc_mut() {
                    if let Some(sel) = doc.pending_selection.as_mut() {
                        sel.focus = false;
                    }
                }
                self.open_find(matches!(mode, ShotMode::Replace));
                self.find.query = "rust".to_owned();
                self.find.replacement = "Rustacean".to_owned();
                self.find.match_case = false;
                self.find.whole_word = false;
                self.find.use_regex = false;
                self.find.escape_mode = false;
                self.find.in_selection = false;
                self.find.scope = None;
                self.find.preserve_case = false;
                self.find.wrap_around = true;
                self.find.dirty = true;
                self.find.auto_jump = true;
                self.find.focus_query = true;
                self.find.focus_replace = false;
                self.find.open = true;
                self.refresh_find_matches();
            }
            ShotMode::MenuFile => self.open_menu_for_shot(MenuKind::File),
            ShotMode::MenuEdit => self.open_menu_for_shot(MenuKind::Edit),
            ShotMode::MenuView => self.open_menu_for_shot(MenuKind::View),
            ShotMode::MenuEncoding => self.open_menu_for_shot(MenuKind::Encoding),
            ShotMode::StatusEncoding => {
                if let Some(anchor) = self.status_encoding_anchor {
                    self.open_menu = Some(crate::app::OpenMenu { kind: MenuKind::Encoding, anchor, above: true });
                } else {
                    self.open_menu_for_shot(MenuKind::Encoding);
                }
            }
            ShotMode::MenuLanguage => self.open_menu_for_shot(MenuKind::Language),
            ShotMode::MenuHelp => self.open_menu_for_shot(MenuKind::Help),
            ShotMode::Goto => {
                self.modal = Modal::GoToLine { input: "91:5".to_owned(), error: None, focus: true };
            }
            ShotMode::FindFiles => {
                self.open_find_in_files(ctx);
                let root = self
                    .workspace
                    .root
                    .clone()
                    .or_else(|| self.active_doc().and_then(|d| d.path.as_ref().and_then(|p| p.parent().map(|p| p.to_path_buf()))));
                let st = &mut self.find_in_files;
                if st.folder.as_ref().map(|p| !p.is_dir()).unwrap_or(true) {
                    st.folder = root;
                }
                st.query = "rust".to_owned();
                st.filter = String::new();
                st.focus_query = false;
                st.error = None;
                let _ = st.start(ctx);
            }
            ShotMode::About => self.modal = Modal::About,
            ShotMode::Shortcuts => self.modal = Modal::Shortcuts,
            ShotMode::Toast => {
                self.toast("已保存 main.rs", ToastKind::Success);
            }
            ShotMode::OpenDocs => {
                self.settings.show_sidebar = true;
                self.sidebar_tab = crate::app::SidebarTab::OpenDocs;
            }
            ShotMode::Select => {
                if let Some(idx) = self.active {
                    let text = self.docs[idx].text.clone();
                    if let Some(pos) = text.find("RustNotepad").or_else(|| text.find("rust")) {
                        let s = crate::document::char_at_byte(&text, pos);
                        let e = crate::document::char_at_byte(&text, pos + 11.min(text.len() - pos));
                        self.docs[idx].pending_selection = Some(crate::document::PendingSelection { primary: e, secondary: s, scroll: false, focus: true });
                        self.focus_editor = true;
                    }
                }
            }
            ShotMode::Demo => self.open_demo(),
            ShotMode::New => self.new_file(),
            ShotMode::Scroll => {
                let lines = self.active_doc().map(|d| d.line_count()).unwrap_or(1);
                let target = if lines > 200 { 200 } else { lines };
                self.submit_goto(&target.to_string());
            }
            ShotMode::End => {
                if let Some(idx) = self.active {
                    // Put the caret at the end of the longest line (exercises horizontal scrolling).
                    let text = self.docs[idx].text.clone();
                    let mut best = (0usize, 0usize);
                    for (i, line) in text.lines().enumerate() {
                        if line.chars().count() >= best.1 {
                            best = (i, line.chars().count());
                        }
                    }
                    let range = crate::document::line_char_range(&text, best.0);
                    let caret = range.end;
                    self.docs[idx].pending_selection = Some(crate::document::PendingSelection { primary: caret, secondary: caret, scroll: true, focus: true });
                    self.docs[idx].pending_scroll = Some(caret);
                    self.focus_editor = true;
                }
            }
            ShotMode::Unsaved => {
                if let Some(idx) = self.active {
                    self.docs[idx].text.push('\n');
                    self.docs[idx].touch();
                    self.docs[idx].pending_selection = Some(crate::document::PendingSelection::caret(self.docs[idx].text.chars().count(), true, true));
                }
                let dirty: Vec<u64> = self.docs.iter().filter(|d| d.is_dirty()).map(|d| d.id).collect();
                self.modal = Modal::ConfirmClose { exit: true, doc_ids: dirty };
            }
        }
    }

    fn open_menu_for_shot(&mut self, kind: MenuKind) {
        if let Some((_, anchor)) = self.menu_anchors.iter().find(|(k, _)| *k == kind).copied() {
            self.open_menu = Some(crate::app::OpenMenu { kind, anchor, above: false });
        }
    }

    pub(crate) fn maybe_shot(&mut self, ctx: &egui::Context) {
        let Some(shot) = &self.shot else { return };
        ctx.request_repaint();
        if shot.frame == u32::MAX {
            return;
        }
        let wait_for_search = shot.frame >= 28
            && matches!(shot.mode, ShotMode::FindFiles)
            && self.find_in_files.running
            && shot.frame < 240;
        if shot.frame >= 28 && !wait_for_search {
            let path = shot.path.clone();
            ctx.request_screenshot(move |image| {
                let [width, height] = image.resolution();
                let width = width as u32;
                let height = height as u32;
                let pixels = image.pixels();
                let mut buf: Vec<u8> = Vec::with_capacity(pixels.len() * 4);
                for p in pixels {
                    let [r, g, b, a] = p.to_array();
                    buf.extend_from_slice(&[r, g, b, a]);
                }
                match image::RgbaImage::from_raw(width, height, buf) {
                    Some(img) => match img.save(&path) {
                        Ok(()) => println!("[screenshot] saved {} ({width}x{height})", path.display()),
                        Err(err) => eprintln!("[screenshot] failed to save {}: {err}", path.display()),
                    },
                    None => eprintln!("[screenshot] invalid image buffer"),
                }
                std::process::exit(0);
            });
            if let Some(shot) = &mut self.shot {
                shot.frame = u32::MAX;
            }
        } else if let Some(shot) = &mut self.shot {
            shot.frame += 1;
        }
    }
}

fn draw_fif_preview(painter: &Painter, ui: &Ui, rect: Rect, m: &FileMatch, pal: &Palette) {
    let cy = rect.center().y + 0.4;
    let loc_font = font_mono(10.8);
    painter.text(
        pos2(rect.left() + 10.0, cy),
        Align2::LEFT_CENTER,
        format!("{}:{}", m.line, m.col + 1),
        loc_font,
        pal.faint,
    );
    let x_start = rect.left() + 74.0;
    let avail = (rect.right() - x_start - 8.0).max(20.0);
    let font = font_mono(11.5);
    let char_w = text_width(ui, "M", font.clone()).max(4.0);
    let mut max_chars = (avail / char_w).floor() as usize;
    if max_chars < 8 {
        max_chars = 8;
    }
    let chars: Vec<char> = m.preview.chars().collect();
    let ms = m.preview_match.min(chars.len());
    let me = (ms + m.preview_len).min(chars.len());
    let (start, end) = if chars.len() <= max_chars {
        (0, chars.len())
    } else {
        let usable = max_chars.saturating_sub(2);
        let match_len = me - ms;
        let mut s = ms.saturating_sub(usable.saturating_sub(match_len) / 2);
        if s + usable > chars.len() {
            s = chars.len() - usable;
        }
        (s, s + usable)
    };
    let mut x = x_start;
    if start > 0 {
        painter.text(pos2(x, cy), Align2::LEFT_CENTER, "…", font.clone(), pal.faint);
        x += text_width(ui, "…", font.clone());
    }
    let m_start = ms.clamp(start, end);
    let m_end = me.clamp(m_start, end);
    let before: String = chars[start..m_start].iter().collect();
    if !before.is_empty() {
        painter.text(pos2(x, cy), Align2::LEFT_CENTER, &before, font.clone(), pal.muted);
        x += text_width(ui, &before, font.clone());
    }
    if m_end > m_start {
        let matched: String = chars[m_start..m_end].iter().collect();
        let mw = text_width(ui, &matched, font.clone());
        let hl = Rect::from_min_size(pos2(x - 2.0, rect.center().y - 9.0), vec2(mw + 4.0, 18.0));
        painter.rect_filled(hl, CornerRadius::same(4), pal.find_match);
        painter.text(pos2(x, cy), Align2::LEFT_CENTER, &matched, font.clone(), pal.text);
        x += mw;
    }
    let after: String = chars[m_end..end].iter().collect();
    if !after.is_empty() {
        painter.text(pos2(x, cy), Align2::LEFT_CENTER, &after, font.clone(), pal.muted);
        x += text_width(ui, &after, font.clone());
    }
    if end < chars.len() {
        painter.text(pos2(x + 1.0, cy), Align2::LEFT_CENTER, "…", font, pal.faint);
    }
}

fn paint_card(ui: &mut Ui, card: Rect, pal: &Palette) {
    let painter = ui.painter();
    painter.add(Shadow { offset: [0, 20], blur: 60, spread: 0, color: pal.shadow }.as_shape(card, 14.0));
    painter.rect_filled(card, CornerRadius::same(14), pal.menu_bg);
    painter.rect_stroke(card, CornerRadius::same(14), Stroke::new(1.0, pal.border), StrokeKind::Inside);
    // subtle accent hairline at the top edge
    let line = Rect::from_min_max(pos2(card.left() + 26.0, card.top()), pos2(card.right() - 26.0, card.top() + 1.5));
    painter.rect_filled(line, CornerRadius::same(1), crate::widgets::blend_alpha_rgb(pal.accent, 0.55, pal.menu_bg));
}

fn fade_color(color: Color32, alpha: f32) -> Color32 {
    let a = alpha.clamp(0.0, 1.0);
    // Color32 is premultiplied; multiply all channels.
    Color32::from_rgba_premultiplied(
        (color.r() as f32 * a).round() as u8,
        (color.g() as f32 * a).round() as u8,
        (color.b() as f32 * a).round() as u8,
        (color.a() as f32 * a).round() as u8,
    )
}

fn ctx_text_width(ctx: &egui::Context, text: &str, font: egui::FontId) -> f32 {
    ctx.fonts_mut(|f| f.layout_no_wrap(text.to_owned(), font, Color32::WHITE).size().x)
}

fn truncate_with_ellipsis_ctx(ctx: &egui::Context, text: &str, font: egui::FontId, max_width: f32) -> String {
    if ctx_text_width(ctx, text, font.clone()) <= max_width {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let candidate = format!("{out}{ch}…");
        if ctx_text_width(ctx, &candidate, font.clone()) > max_width {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() { "…".to_owned() } else { format!("{out}…") }
}
