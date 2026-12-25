use eframe::egui::{
    self, Color32, CornerRadius, CursorIcon, FontId, Galley, Margin, Response, Sense,
    Stroke, StrokeKind, TextStyle, Theme, ThemePreference, Ui, Vec2,
};
use std::sync::Arc;

pub const WINDOW_CORNER_RADIUS: u8 = 12;

/// Colors copied from the original TypeScript/Electron renderer styles.css.
#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color32,
    pub fg: Color32,
    pub muted: Color32,
    pub border: Color32,
    pub tabbar_bg: Color32,
    pub tab_hover: Color32,
    pub tab_active_bg: Color32,
    pub accent: Color32,
    pub selection: Color32,
    pub match_bg: Color32,
    pub toast_bg: Color32,
    pub success: Color32,
    pub danger: Color32,
    pub window_button_bg: Color32,
    pub window_button_hover: Color32,
    pub window_button_fg: Color32,
}

impl Palette {
    pub const fn light() -> Self {
        Self {
            bg: Color32::from_rgb(0xff, 0xff, 0xff),
            fg: Color32::from_rgb(0x1b, 0x1c, 0x1e),
            muted: Color32::from_rgb(0x77, 0x78, 0x7c),
            border: Color32::from_rgb(0xe4, 0xe4, 0xe6),
            tabbar_bg: Color32::from_rgb(0xf2, 0xf2, 0xf3),
            tab_hover: Color32::from_rgb(0xe9, 0xe9, 0xeb),
            tab_active_bg: Color32::from_rgb(0xff, 0xff, 0xff),
            accent: Color32::from_rgb(0x2f, 0x6f, 0xeb),
            selection: Color32::from_rgb(0xcf, 0xe0, 0xff),
            match_bg: Color32::from_rgb(0xff, 0xe9, 0xa6),
            toast_bg: Color32::from_rgb(0x2b, 0x2b, 0x2e),
            success: Color32::from_rgb(0x22, 0xa0, 0x6b),
            danger: Color32::from_rgb(0xd1, 0x43, 0x43),
            window_button_bg: Color32::from_rgb(0xe1, 0xe1, 0xe1),
            window_button_hover: Color32::from_rgb(0xd4, 0xd4, 0xd6),
            window_button_fg: Color32::from_rgb(0x00, 0x00, 0x00),
        }
    }

    pub const fn dark() -> Self {
        Self {
            bg: Color32::from_rgb(0x1e, 0x1e, 0x20),
            fg: Color32::from_rgb(0xe6, 0xe6, 0xe8),
            muted: Color32::from_rgb(0x93, 0x94, 0x9a),
            border: Color32::from_rgb(0x30, 0x30, 0x34),
            tabbar_bg: Color32::from_rgb(0x24, 0x24, 0x27),
            tab_hover: Color32::from_rgb(0x2c, 0x2c, 0x30),
            tab_active_bg: Color32::from_rgb(0x1e, 0x1e, 0x20),
            accent: Color32::from_rgb(0x6e, 0xa0, 0xff),
            selection: Color32::from_rgb(0x2c, 0x4a, 0x7a),
            match_bg: Color32::from_rgb(0x5a, 0x4a, 0x1a),
            toast_bg: Color32::from_rgb(0x3a, 0x3a, 0x3f),
            success: Color32::from_rgb(0x22, 0xa0, 0x6b),
            danger: Color32::from_rgb(0xd1, 0x43, 0x43),
            window_button_bg: Color32::from_rgb(0x3a, 0x3a, 0x3e),
            window_button_hover: Color32::from_rgb(0x4a, 0x4a, 0x50),
            window_button_fg: Color32::from_rgb(0xf0, 0xf0, 0xf2),
        }
    }
}

pub fn palette(ui: &Ui) -> Palette {
    if ui.visuals().dark_mode {
        Palette::dark()
    } else {
        Palette::light()
    }
}

pub fn palette_ctx(ctx: &egui::Context) -> Palette {
    if ctx.style().visuals.dark_mode {
        Palette::dark()
    } else {
        Palette::light()
    }
}

/// Install the original app palette and typography for both OS themes.
pub fn install(ctx: &egui::Context) {
    ctx.options_mut(|o| {
        o.fallback_theme = Theme::Light;
        o.zoom_with_keyboard = false;
    });
    let preference = match std::env::var("YIJI_THEME").ok().as_deref() {
        Some("dark") => ThemePreference::Dark,
        Some("light") => ThemePreference::Light,
        _ => ThemePreference::System,
    };
    ctx.set_theme(preference);

    for theme in [Theme::Light, Theme::Dark] {
        let p = match theme {
            Theme::Light => Palette::light(),
            Theme::Dark => Palette::dark(),
        };
        let mut v = match theme {
            Theme::Light => egui::Visuals::light(),
            Theme::Dark => egui::Visuals::dark(),
        };
        v.override_text_color = Some(p.fg);
        v.panel_fill = p.bg;
        v.window_fill = p.bg;
        v.extreme_bg_color = p.tabbar_bg;
        v.faint_bg_color = p.tabbar_bg;
        v.code_bg_color = p.tabbar_bg;
        v.window_stroke = Stroke::new(1.0, p.border);
        v.window_corner_radius = CornerRadius::same(12);
        v.menu_corner_radius = CornerRadius::same(10);
        v.popup_shadow = egui::epaint::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(40),
        };
        v.hyperlink_color = p.accent;
        v.selection.bg_fill = p.selection;
        v.selection.stroke = Stroke::new(1.0, p.accent);
        v.text_cursor.stroke = Stroke::new(2.0, p.accent);

        for w in [
            &mut v.widgets.noninteractive,
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.bg_stroke = Stroke::NONE;
            w.expansion = 0.0;
        }
        v.widgets.noninteractive.bg_fill = Color32::TRANSPARENT;
        v.widgets.noninteractive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.fg);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.border);

        v.widgets.inactive.bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.fg);
        v.widgets.inactive.corner_radius = CornerRadius::same(6);

        v.widgets.hovered.bg_fill = p.tab_hover;
        v.widgets.hovered.weak_bg_fill = p.tab_hover;
        v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.fg);
        v.widgets.hovered.corner_radius = CornerRadius::same(6);

        v.widgets.active.bg_fill = p.tab_hover;
        v.widgets.active.weak_bg_fill = p.tab_hover;
        v.widgets.active.fg_stroke = Stroke::new(1.0, p.fg);
        v.widgets.active.corner_radius = CornerRadius::same(6);

        v.widgets.open.bg_fill = p.tab_hover;
        v.widgets.open.weak_bg_fill = p.tab_hover;
        v.widgets.open.fg_stroke = Stroke::new(1.0, p.fg);
        v.widgets.open.corner_radius = CornerRadius::same(6);

        ctx.set_visuals_of(theme, v);
        ctx.style_mut_of(theme, |style| {
            style.spacing.item_spacing = egui::vec2(8.0, 6.0);
            style.spacing.button_padding = egui::vec2(8.0, 4.0);
            style.spacing.interact_size = egui::vec2(36.0, 24.0);
            style.spacing.menu_margin = Margin::same(6);
            style.spacing.window_margin = Margin::same(18);
            // Keep the floating scrollbar at a constant width instead of
            // animating thicker/thinner on hover, which can flicker near edges.
            let mut scroll = egui::style::ScrollStyle::floating();
            scroll.bar_width = 6.0;
            scroll.floating_width = 6.0;
            style.spacing.scroll = scroll;
            style.text_styles.insert(TextStyle::Small, FontId::proportional(11.5));
            style.text_styles.insert(TextStyle::Body, FontId::proportional(13.0));
            style.text_styles.insert(TextStyle::Button, FontId::proportional(13.0));
            style.text_styles.insert(TextStyle::Heading, FontId::proportional(15.0));
            style.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.0));
        });
    }
}

pub fn layout_text(
    ui: &Ui,
    text: &str,
    wrap_width: f32,
    font: FontId,
    color: Color32,
    line_height: f32,
) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, wrap_width);
    for section in &mut job.sections {
        section.format.line_height = Some(line_height);
    }
    ui.fonts(|f| f.layout_job(job))
}

pub fn layout_text_ranges(
    ui: &Ui,
    text: &str,
    wrap_width: f32,
    font: FontId,
    color: Color32,
    line_height: f32,
    ranges: &[(usize, usize)],
    bg: Color32,
) -> Arc<Galley> {
    let mut job = egui::text::LayoutJob {
        text: text.to_owned(),
        wrap: egui::text::TextWrapping {
            max_width: wrap_width,
            ..Default::default()
        },
        break_on_newline: true,
        ..Default::default()
    };
    let base = egui::TextFormat {
        font_id: font.clone(),
        color,
        line_height: Some(line_height),
        ..Default::default()
    };
    let mut pos = 0usize;
    let text_len = text.len();
    for &(raw_start, raw_end) in ranges {
        let start = raw_start.min(text_len);
        let end = raw_end.min(text_len);
        if !text.is_char_boundary(start) || !text.is_char_boundary(end) || end <= start {
            continue;
        }
        if start > pos {
            job.sections.push(egui::text::LayoutSection {
                leading_space: 0.0,
                byte_range: pos..start,
                format: base.clone(),
            });
        }
        let start = start.max(pos);
        if end > start {
            let mut fmt = base.clone();
            fmt.background = bg;
            job.sections.push(egui::text::LayoutSection {
                leading_space: 0.0,
                byte_range: start..end,
                format: fmt,
            });
        }
        pos = end.max(pos);
    }
    if pos < text.len() {
        job.sections.push(egui::text::LayoutSection {
            leading_space: 0.0,
            byte_range: pos..text.len(),
            format: base.clone(),
        });
    }
    if job.sections.is_empty() {
        job.sections.push(egui::text::LayoutSection {
            leading_space: 0.0,
            byte_range: 0..0,
            format: base,
        });
    }
    ui.fonts(|f| f.layout_job(job))
}

pub fn layout_no_wrap(ui: &Ui, text: &str, font: FontId, color: Color32) -> Arc<Galley> {
    ui.painter().layout_no_wrap(text.to_owned(), font, color)
}

pub fn elide(ui: &Ui, text: &str, font: FontId, color: Color32, max_width: f32) -> Arc<Galley> {
    let full = layout_no_wrap(ui, text, font.clone(), color);
    if full.size().x <= max_width || max_width <= 0.0 {
        return full;
    }
    let ellipsis = "…";
    let ell_w = layout_no_wrap(ui, ellipsis, font.clone(), color).size().x;
    if ell_w > max_width {
        return layout_no_wrap(ui, ellipsis, font, color);
    }
    let chars: Vec<char> = text.chars().collect();
    let mut low = 0usize;
    let mut high = chars.len();
    let mut best = String::new();
    while low < high {
        let mid = (low + high + 1) / 2;
        let candidate = format!("{}{}", chars[..mid].iter().collect::<String>(), ellipsis);
        let w = layout_no_wrap(ui, &candidate, font.clone(), color).size().x;
        if w <= max_width {
            low = mid;
            best = candidate;
        } else {
            high = mid.saturating_sub(1);
        }
    }
    if best.is_empty() {
        best = ellipsis.to_string();
    }
    layout_no_wrap(ui, &best, font, color)
}

#[derive(Clone, Copy)]
pub enum ButtonKind {
    /// Small transparent button used in dialog headers/footers.
    Header,
    /// Bordered neutral dialog button.
    Outline,
    /// Accent filled dialog button.
    Primary,
    /// Bare accent text link.
    Link,
}

pub fn button(
    ui: &mut Ui,
    _id_salt: impl std::hash::Hash,
    text: &str,
    kind: ButtonKind,
    active: bool,
) -> Response {
    let p = palette(ui);
    let (font_size, height, pad_x, radius) = match kind {
        ButtonKind::Header => (12.0, 24.0, 8.0, 5),
        ButtonKind::Outline | ButtonKind::Primary => (13.0, 32.0, 16.0, 7),
        ButtonKind::Link => (12.0, 18.0, 0.0, 4),
    };
    let font = FontId::proportional(font_size);
    let measure = layout_no_wrap(ui, text, font.clone(), p.fg);
    let width = (measure.size().x + 2.0 * pad_x).max(12.0);
    let desired = Vec2::new(width, height);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text)
    });
    let hovered = response.hovered();
    let (fill, stroke, text_color) = match kind {
        ButtonKind::Header => {
            if hovered {
                (p.tab_hover, Stroke::NONE, p.fg)
            } else {
                (Color32::TRANSPARENT, Stroke::NONE, p.muted)
            }
        }
        ButtonKind::Outline => {
            if hovered {
                (p.tabbar_bg, Stroke::new(1.0, p.border), p.fg)
            } else {
                (Color32::TRANSPARENT, Stroke::new(1.0, p.border), p.fg)
            }
        }
        ButtonKind::Primary => (p.accent, Stroke::new(1.0, p.accent), Color32::WHITE),
        ButtonKind::Link => {
            if active || hovered {
                (p.tab_hover, Stroke::NONE, p.accent)
            } else {
                (Color32::TRANSPARENT, Stroke::NONE, p.accent)
            }
        }
    };
    if ui.is_rect_visible(rect) {
        if fill != Color32::TRANSPARENT {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(radius), fill);
        }
        if stroke != Stroke::NONE {
            ui.painter().rect(
                rect,
                CornerRadius::same(radius),
                Color32::TRANSPARENT,
                stroke,
                StrokeKind::Inside,
            );
        }
        let galley = layout_no_wrap(ui, text, font, text_color);
        let pos = rect.center() - galley.size() / 2.0;
        ui.painter().galley(pos, galley, text_color);
        if matches!(kind, ButtonKind::Link) && hovered {
            ui.painter().hline(
                rect.x_range(),
                rect.bottom().min(rect.center().y + 9.0),
                Stroke::new(1.0, text_color),
            );
        }
    }
    if response.hovered() {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response
}

pub fn menu_separator(ui: &mut Ui, width: f32) {
    let p = palette(ui);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 9.0), Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .hline(rect.x_range(), rect.center().y, Stroke::new(1.0, p.border));
    }
}

pub fn menu_item_enabled(
    ui: &mut Ui,
    _id_salt: impl std::hash::Hash,
    label: &str,
    shortcut: &str,
    width: f32,
    enabled: bool,
) -> Response {
    let p = palette(ui);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 24.0), sense);
    let hovered = enabled && response.hovered();
    let fg = if enabled { p.fg } else { p.muted };
    if ui.is_rect_visible(rect) {
        if hovered {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), p.tab_hover);
        }
        let font = FontId::proportional(13.0);
        let galley = layout_no_wrap(ui, label, font, fg);
        let pos = egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0);
        ui.painter().galley(pos, galley, fg);
        if !shortcut.is_empty() {
            let sfont = FontId::proportional(11.0);
            let sgalley = layout_no_wrap(ui, shortcut, sfont, p.muted);
            let spos = egui::pos2(
                rect.right() - 8.0 - sgalley.size().x,
                rect.center().y - sgalley.size().y / 2.0,
            );
            ui.painter().galley(spos, sgalley, p.muted);
        }
    }
    if hovered {
        ui.ctx().set_cursor_icon(CursorIcon::PointingHand);
    }
    response
}

pub fn menu_item(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash,
    label: &str,
    shortcut: &str,
    width: f32,
) -> Response {
    menu_item_enabled(ui, id_salt, label, shortcut, width, true)
}

#[derive(Clone, Copy, Default)]
pub struct TextEditContextOutcome {
    pub changed: bool,
    pub cursor: Option<usize>,
}

pub(crate) fn byte_index_at_char(text: &str, char_idx: usize) -> usize {
    text.char_indices()
        .nth(char_idx)
        .map(|(b, _)| b)
        .unwrap_or(text.len())
}

pub(crate) fn shortcut_label(mac: &'static str, other: &'static str) -> &'static str {
    if cfg!(target_os = "macos") {
        mac
    } else {
        other
    }
}

pub fn text_edit_context_menu(
    output: &egui::widgets::text_edit::TextEditOutput,
    text: &mut String,
    zh: bool,
    password: bool,
) -> TextEditContextOutcome {
    let mut outcome = TextEditContextOutcome::default();
    let widget_id = output.response.id;
    let menu_w = 184.0;
    output.response.context_menu(|ui| {
        ui.set_width(menu_w);
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 2.0);
        let ctx = ui.ctx().clone();
        let char_count = text.chars().count();
        let cursor_opt = output.state.cursor.char_range();
        let cursor = cursor_opt.unwrap_or_else(|| {
            egui::text::CCursorRange::one(egui::text::CCursor::new(char_count))
        });
        let sorted = cursor.sorted();
        let start_char = sorted[0].index.min(char_count);
        let end_char = sorted[1].index.min(char_count);
        let has_selection = cursor_opt.is_some() && start_char < end_char;
        let has_text = !text.is_empty();
        let current = (cursor, text.clone());
        let mut undoer = output.state.undoer();
        let can_undo = undoer.has_undo(&current);
        let can_redo = undoer.has_redo(&current);

        let undo_resp = menu_item_enabled(
            ui,
            "ctx_undo",
            if zh { "撤销" } else { "Undo" },
            shortcut_label("⌘Z", "Ctrl+Z"),
            menu_w,
            can_undo,
        );
        let redo_resp = menu_item_enabled(
            ui,
            "ctx_redo",
            if zh { "重做" } else { "Redo" },
            shortcut_label("⇧⌘Z", "Ctrl+Y"),
            menu_w,
            can_redo,
        );
        menu_separator(ui, menu_w);
        let cut_resp = menu_item_enabled(
            ui,
            "ctx_cut",
            if zh { "剪切" } else { "Cut" },
            shortcut_label("⌘X", "Ctrl+X"),
            menu_w,
            !password && has_selection,
        );
        let copy_resp = menu_item_enabled(
            ui,
            "ctx_copy",
            if zh { "复制" } else { "Copy" },
            shortcut_label("⌘C", "Ctrl+C"),
            menu_w,
            !password && has_selection,
        );
        let paste_resp = menu_item_enabled(
            ui,
            "ctx_paste",
            if zh { "粘贴" } else { "Paste" },
            shortcut_label("⌘V", "Ctrl+V"),
            menu_w,
            true,
        );
        menu_separator(ui, menu_w);
        let select_all_resp = menu_item_enabled(
            ui,
            "ctx_select_all",
            if zh { "全选" } else { "Select All" },
            shortcut_label("⌘A", "Ctrl+A"),
            menu_w,
            has_text,
        );

        if can_undo && undo_resp.clicked() {
            if let Some((new_range, new_text)) = undoer.undo(&current).cloned() {
                let mut state = output.state.clone();
                state.set_undoer(undoer);
                state.cursor.set_char_range(Some(new_range));
                state.store(&ctx, widget_id);
                if *text != new_text {
                    *text = new_text;
                    outcome.changed = true;
                }
                outcome.cursor = Some(new_range.primary.index);
            }
            ctx.memory_mut(|m| m.request_focus(widget_id));
            ctx.request_repaint();
            ui.close_menu();
        } else if can_redo && redo_resp.clicked() {
            if let Some((new_range, new_text)) = undoer.redo(&current).cloned() {
                let mut state = output.state.clone();
                state.set_undoer(undoer);
                state.cursor.set_char_range(Some(new_range));
                state.store(&ctx, widget_id);
                if *text != new_text {
                    *text = new_text;
                    outcome.changed = true;
                }
                outcome.cursor = Some(new_range.primary.index);
            }
            ctx.memory_mut(|m| m.request_focus(widget_id));
            ctx.request_repaint();
            ui.close_menu();
        } else if !password && has_selection && cut_resp.clicked() {
            let start_b = byte_index_at_char(text, start_char);
            let end_b = byte_index_at_char(text, end_char);
            if start_b < end_b {
                ctx.copy_text(text[start_b..end_b].to_string());
                undoer.add_undo(&current);
                text.replace_range(start_b..end_b, "");
                let new_range =
                    egui::text::CCursorRange::one(egui::text::CCursor::new(start_char));
                let mut state = output.state.clone();
                state.set_undoer(undoer);
                state.cursor.set_char_range(Some(new_range));
                state.store(&ctx, widget_id);
                outcome.changed = true;
                outcome.cursor = Some(start_char);
            }
            ctx.memory_mut(|m| m.request_focus(widget_id));
            ctx.request_repaint();
            ui.close_menu();
        } else if !password && has_selection && copy_resp.clicked() {
            let start_b = byte_index_at_char(text, start_char);
            let end_b = byte_index_at_char(text, end_char);
            if start_b < end_b {
                ctx.copy_text(text[start_b..end_b].to_string());
            }
            ctx.memory_mut(|m| m.request_focus(widget_id));
            ui.close_menu();
        } else if paste_resp.clicked() {
            if cursor_opt.is_none() {
                let mut state = output.state.clone();
                state.cursor.set_char_range(Some(cursor));
                state.store(&ctx, widget_id);
                outcome.cursor = Some(cursor.primary.index);
            }
            ctx.memory_mut(|m| m.request_focus(widget_id));
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            ctx.request_repaint();
            ui.close_menu();
        } else if has_text && select_all_resp.clicked() {
            let new_range = egui::text::CCursorRange::two(
                egui::text::CCursor::new(0),
                egui::text::CCursor::new(char_count),
            );
            let mut state = output.state.clone();
            state.cursor.set_char_range(Some(new_range));
            state.store(&ctx, widget_id);
            outcome.cursor = Some(char_count);
            ctx.memory_mut(|m| m.request_focus(widget_id));
            ctx.request_repaint();
            ui.close_menu();
        }
    });
    outcome
}

pub fn copy_context_menu(response: &Response, text: &str, zh: bool) {
    let menu_w = 112.0;
    let can_copy = !text.trim().is_empty();
    response.context_menu(|ui| {
        ui.set_width(menu_w);
        ui.spacing_mut().item_spacing = egui::vec2(0.0, 2.0);
        if can_copy
            && menu_item_enabled(
                ui,
                "ctx_copy_text",
                if zh { "复制" } else { "Copy" },
                "",
                menu_w,
                can_copy,
            )
            .clicked()
        {
            ui.ctx().copy_text(text.to_string());
            ui.close_menu();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::byte_index_at_char;

    #[test]
    fn byte_index_at_char_handles_utf8_and_bounds() {
        let text = "a你b好";
        assert_eq!(byte_index_at_char(text, 0), 0);
        assert_eq!(byte_index_at_char(text, 1), 1);
        assert_eq!(byte_index_at_char(text, 2), 4);
        assert_eq!(byte_index_at_char(text, 3), 5);
        assert_eq!(byte_index_at_char(text, 4), text.len());
        assert_eq!(byte_index_at_char(text, 99), text.len());
    }
}

pub fn input_frame<R>(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui) -> R) -> egui::InnerResponse<R> {
    let p = palette(ui);
    egui::Frame::new()
        .fill(p.tabbar_bg)
        .stroke(Stroke::new(1.0, p.border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin {
            left: 9,
            right: 9,
            top: 7,
            bottom: 7,
        })
        .show(ui, add_contents)
}

