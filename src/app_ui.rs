fn paint_bar_button(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    text: &str,
    font_size: f32,
    active: bool,
    p: theme::Palette,
) -> egui::Response {
    let response = ui.interact(rect, id, Sense::click());
    let fill = if active || response.hovered() {
        p.tab_hover
    } else {
        Color32::TRANSPARENT
    };
    let color = if active {
        p.accent
    } else if response.hovered() {
        p.fg
    } else {
        p.muted
    };
    if fill != Color32::TRANSPARENT {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), fill);
    }
    let font = FontId::proportional(font_size);
    let galley = theme::layout_no_wrap(ui, text, font, color);
    let pos = rect.center() - galley.size() / 2.0;
    ui.painter().galley(pos, galley, color);
    response
}

#[derive(Clone, Copy)]
enum WindowButtonKind {
    Minimize,
    Maximize,
    Restore,
    Close,
}

fn paint_window_button(
    ui: &mut Ui,
    rect: Rect,
    id: egui::Id,
    kind: WindowButtonKind,
    p: theme::Palette,
) -> egui::Response {
    let response = ui.interact(rect, id, Sense::click());
    let fill = if response.hovered() {
        p.window_button_hover
    } else {
        p.window_button_bg
    };
    let radius = (rect.height() * 0.5).round() as u8;
    ui.painter()
        .rect_filled(rect, CornerRadius::same(radius), fill);
    let color = p.window_button_fg;
    let stroke = Stroke::new(1.5, color);
    let c = rect.center();
    let painter = ui.painter();
    match kind {
        WindowButtonKind::Minimize => {
            painter.line_segment(
                [
                    egui::pos2(c.x - 5.0, c.y),
                    egui::pos2(c.x + 5.0, c.y),
                ],
                stroke,
            );
        }
        WindowButtonKind::Maximize => {
            let r = Rect::from_center_size(c, egui::vec2(9.0, 9.0));
            painter.rect_stroke(
                r,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        WindowButtonKind::Restore => {
            let front = Rect::from_min_size(
                egui::pos2(c.x - 4.25, c.y - 1.75),
                egui::vec2(7.5, 7.5),
            );
            let back = Rect::from_min_size(
                egui::pos2(c.x - 1.75, c.y - 4.25),
                egui::vec2(7.5, 7.5),
            );
            painter.rect_stroke(
                back,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
            painter.rect_filled(front, CornerRadius::same(1), fill);
            painter.rect_stroke(
                front,
                CornerRadius::same(1),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
        WindowButtonKind::Close => {
            let r = 4.5;
            painter.line_segment(
                [egui::pos2(c.x - r, c.y - r), egui::pos2(c.x + r, c.y + r)],
                stroke,
            );
            painter.line_segment(
                [egui::pos2(c.x + r, c.y - r), egui::pos2(c.x - r, c.y + r)],
                stroke,
            );
        }
    }
    response
}

#[derive(Clone, Copy)]
enum SearchButtonKind {
    Previous,
    Next,
    Close,
}

fn paint_search_glyph(ui: &Ui, rect: Rect, color: Color32) {
    let c = rect.center() + egui::vec2(-1.0, -0.5);
    let stroke = Stroke::new(1.35, color);
    ui.painter().circle_stroke(c, 4.0, stroke);
    ui.painter().line_segment(
        [
            egui::pos2(c.x + 2.8, c.y + 2.8),
            egui::pos2(c.x + 5.4, c.y + 5.4),
        ],
        stroke,
    );
}

fn paint_search_button(
    ui: &mut Ui,
    kind: SearchButtonKind,
    enabled: bool,
    p: theme::Palette,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), Sense::click());
    let hovered = response.hovered() && enabled;
    if hovered {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), p.tab_hover);
    }
    let color = if !enabled {
        p.muted.gamma_multiply(0.35)
    } else if hovered {
        p.fg
    } else {
        p.muted
    };
    let stroke = Stroke::new(1.45, color);
    let c = rect.center();
    let painter = ui.painter();
    match kind {
        SearchButtonKind::Previous => {
            painter.line_segment(
                [egui::pos2(c.x - 3.2, c.y + 1.8), egui::pos2(c.x, c.y - 1.5)],
                stroke,
            );
            painter.line_segment(
                [egui::pos2(c.x, c.y - 1.5), egui::pos2(c.x + 3.2, c.y + 1.8)],
                stroke,
            );
        }
        SearchButtonKind::Next => {
            painter.line_segment(
                [egui::pos2(c.x - 3.2, c.y - 1.8), egui::pos2(c.x, c.y + 1.5)],
                stroke,
            );
            painter.line_segment(
                [egui::pos2(c.x, c.y + 1.5), egui::pos2(c.x + 3.2, c.y - 1.8)],
                stroke,
            );
        }
        SearchButtonKind::Close => {
            let r = 3.6;
            painter.line_segment(
                [egui::pos2(c.x - r, c.y - r), egui::pos2(c.x + r, c.y + r)],
                stroke,
            );
            painter.line_segment(
                [egui::pos2(c.x + r, c.y - r), egui::pos2(c.x - r, c.y + r)],
                stroke,
            );
        }
    }
    response
}

fn paint_dotted_underline(ui: &Ui, rect: Rect, color: Color32) {
    let y = (rect.bottom() - 2.0).max(rect.top());
    let mut x = rect.left();
    let painter = ui.painter();
    while x < rect.right() {
        painter.circle_filled(egui::pos2(x, y), 0.65, color);
        x += 3.5;
    }
}

fn find_matches(text: &str, query: &str) -> Vec<(usize, usize)> {
    if query.is_empty() {
        return Vec::new();
    }
    if query.is_ascii() && text.is_ascii() {
        let tb = text.as_bytes();
        let qb = query.as_bytes();
        let mut matches = Vec::new();
        let mut i = 0usize;
        while i + qb.len() <= tb.len() {
            if tb[i..i + qb.len()].eq_ignore_ascii_case(qb) {
                matches.push((i, i + qb.len()));
                i += qb.len();
            } else {
                i += 1;
            }
        }
        return matches;
    }
    let qlower: Vec<char> = query.chars().flat_map(|c| c.to_lowercase()).collect();
    if qlower.is_empty() {
        return Vec::new();
    }
    // Map each lowercased character back to its original character and byte
    // span so matches always stay aligned to original UTF-8 character boundaries.
    let mut lowered: Vec<(char, usize, usize, usize)> = Vec::new();
    for (char_index, (byte, ch)) in text.char_indices().enumerate() {
        let end = byte + ch.len_utf8();
        for lc in ch.to_lowercase() {
            lowered.push((lc, byte, end, char_index));
        }
    }
    let mut matches = Vec::new();
    let mut i = 0usize;
    while i + qlower.len() <= lowered.len() {
        let end_index = i + qlower.len() - 1;
        let starts_on_char_boundary = i == 0 || lowered[i - 1].3 != lowered[i].3;
        let ends_on_char_boundary =
            end_index + 1 == lowered.len() || lowered[end_index + 1].3 != lowered[end_index].3;
        if starts_on_char_boundary
            && ends_on_char_boundary
            && lowered[i..=end_index]
                .iter()
                .zip(qlower.iter())
                .all(|((wc, _, _, _), qc)| wc == qc)
        {
            matches.push((lowered[i].1, lowered[end_index].2));
            i += qlower.len();
        } else {
            i += 1;
        }
    }
    matches
}

fn refresh_find_cache(
    tab_id: u64,
    tab_rev: u64,
    content: &str,
    query: &str,
    cache_tab: &mut u64,
    cache_rev: &mut u64,
    cache_query: &mut String,
    cache_matches: &mut Vec<(usize, usize)>,
) {
    if query.is_empty() {
        cache_matches.clear();
        *cache_tab = tab_id;
        *cache_rev = tab_rev;
        cache_query.clear();
    } else if *cache_tab != tab_id || *cache_rev != tab_rev || cache_query.as_str() != query {
        *cache_matches = find_matches(content, query);
        *cache_tab = tab_id;
        *cache_rev = tab_rev;
        cache_query.clear();
        cache_query.push_str(query);
    }
}

fn char_index_at_byte(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].chars().count()
}

fn line_start_char(text: &str, line: usize) -> usize {
    if line <= 1 {
        return 0;
    }
    let mut current = 1usize;
    let mut chars = 0usize;
    for ch in text.chars() {
        if current >= line {
            break;
        }
        chars += 1;
        if ch == '\n' {
            current += 1;
        }
    }
    chars
}

fn ime_area_rect(row: Rect, clip_right: f32, windows: bool) -> Rect {
    let top = row.top();
    let bottom = row.bottom().max(top + 1.0);
    let left = row.left();
    if windows {
        // winit on Windows feeds this to IMM32 as CFS_EXCLUDE rcArea.
        // A zero-width area can be ignored by the IME, which then falls
        // back to the default (bottom-of-window) candidate position.
        let right = (clip_right - 12.0).max(left + 48.0);
        Rect::from_min_max(egui::pos2(left, top), egui::pos2(right, bottom))
    } else {
        Rect::from_min_max(egui::pos2(left, top), egui::pos2(left + 2.0, bottom))
    }
}

/// Vertical caret bounds matching CodeMirror's inline-range cursor:
/// from baseline - font ascent to baseline + font descent, using the glyph
/// metrics of the row where the caret sits.
fn caret_span(row: Rect, galley_pos_y: f32, glyph_metrics: Option<(f32, f32, f32)>) -> (f32, f32) {
    if let Some((baseline_rel, ascent, font_height)) = glyph_metrics {
        let baseline = galley_pos_y + baseline_rel;
        let ascent = ascent.clamp(0.0, font_height);
        let descent = (font_height - ascent).max(0.0);
        return (baseline - ascent, baseline + descent);
    }
    let center = (row.top() + row.bottom()) * 0.5;
    let height = row.height().max(1.0);
    (center - height * 0.5, center + height * 0.5)
}

impl App {
    pub fn flush_debounced_actions(&mut self, ctx: &egui::Context) {
        if let Some((_, at)) = &self.toast {
            if at.elapsed() > Duration::from_millis(3200) {
                self.toast = None;
            }
        }
        if self.panel_visible {
            if let Some(at) = self.retranslate_at {
                if Instant::now() >= at {
                    let current = self.active_tab().map(|t| t.content.clone()).unwrap_or_default();
                    if self.retranslate_force || current != self.last_translated_content {
                        self.start_translation();
                    } else {
                        self.retranslate_at = None;
                    }
                }
            }
        } else {
            self.retranslate_at = None;
        }
        if self.panel_visible && self.translation.is_some() {
            ctx.request_repaint_after(Duration::from_millis(50));
        }
    }

    pub fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        if self.settings_open || self.audit_open || self.confirm.is_some() {
            return;
        }
        let events = ctx.input(|i| i.events.clone());
        // CodeMirror's search keymap uses F3 / Shift+F3 for next/previous.
        for event in &events {
            if let egui::Event::Key { key, pressed: true, modifiers, .. } = event {
                if matches!(key, egui::Key::F3) {
                    self.find_open = true;
                    self.find_jump = Some(if modifiers.shift { -1 } else { 1 });
                }
            }
        }
        for event in events {
            let egui::Event::Key { key, pressed: true, modifiers, .. } = event else { continue };
            if !modifiers.command || modifiers.alt {
                continue;
            }
            let shift = modifiers.shift;
            match (key, shift) {
                (egui::Key::N, false) => self.new_tab(),
                (egui::Key::O, false) => self.launch_open_dialog(),
                (egui::Key::S, false) => {
                    let index = self.active;
                    self.save_tab(index, false);
                }
                (egui::Key::S, true) => {
                    let index = self.active;
                    self.save_tab(index, true);
                }
                (egui::Key::W, false) => {
                    if let Some(tab) = self.active_tab() {
                        let id = tab.id;
                        self.close_tab_request(id);
                    }
                }
                (egui::Key::Q, false) => {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
                (egui::Key::F, false) => {
                    self.find_open = true;
                    self.find_focus = true;
                }
                (egui::Key::T, true) => self.toggle_panel(),
                (egui::Key::R, true) => {
                    if self.panel_visible {
                        self.start_translation();
                    }
                }
                (egui::Key::A, true) => self.open_audit(),
                (egui::Key::Comma, _) => self.open_settings(),
                (egui::Key::Equals | egui::Key::Plus, _) => self.zoom(1.0),
                (egui::Key::Minus, false) => self.zoom(-1.0),
                (egui::Key::Num0, false) => self.zoom_reset(),
                _ => {}
            }
        }
    }

    pub fn zoom(&mut self, delta: f32) {
        self.font_size = (self.font_size + delta).clamp(10.0, 30.0);
        self.mark_session_changed();
    }

    pub fn zoom_reset(&mut self) {
        self.font_size = 15.0;
        self.mark_session_changed();
    }

    pub fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let dropped = ctx.input(|i| i.raw.dropped_files.clone());
        if dropped.is_empty() {
            return;
        }
        for file in dropped {
            if let Some(path) = file.path {
                self.open_path_with_toast(&path, true);
            }
        }
    }

    pub fn toast_error_for(&mut self, err: String, path: &Path) {
        let base = match err.as_str() {
            "TOO_LARGE" => self.t("文件超过 5 MB，暂不支持打开", "Files larger than 5 MB are not supported yet").to_string(),
            "BINARY" => self.t("这看起来不是文本文件", "This does not look like a text file").to_string(),
            "ENCODING" => self.t("不是有效的 UTF-8 文本文件，暂不支持打开", "This file is not valid UTF-8 text").to_string(),
            _ => self.t("无法打开这个文件", "Could not open this file").to_string(),
        };
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| path.to_string_lossy().to_string());
        self.show_toast(format!("{base}：{name}"));
    }

    pub fn top_bar(&mut self, ctx: &egui::Context) {
        let p = theme::palette_ctx(ctx);
        let zh = self.lang == Lang::Zh;
        let mut menu_action: Option<&'static str> = None;
        let mut clicked_tab: Option<u64> = None;
        let mut close_tab: Option<u64> = None;
        let mut toggle_translate = false;
        let mut menu_clicked = false;
        let mut menu_rect = Rect::NOTHING;
        let active = self.active;

        let new_tooltip = if cfg!(target_os = "macos") {
            self.t("新建 (⌘N)", "New (⌘N)")
        } else {
            self.t("新建 (Ctrl+N)", "New (Ctrl+N)")
        };
        let translate_tooltip = if cfg!(target_os = "macos") {
            self.t("翻译 (⇧⌘T)", "Translate (⇧⌘T)")
        } else {
            self.t("翻译 (Ctrl+Shift+T)", "Translate (Ctrl+Shift+T)")
        };
        let menu_tooltip = self.t("菜单", "Menu");

        egui::TopBottomPanel::top("topbar")
            .exact_height(38.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin::ZERO),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                let bar = ui.max_rect();
                let radius = if self.window_state.maximized {
                    0
                } else {
                    theme::WINDOW_CORNER_RADIUS
                };
                ui.painter().rect_filled(
                    bar,
                    CornerRadius {
                        nw: radius,
                        ne: radius,
                        sw: 0,
                        se: 0,
                    },
                    p.tabbar_bg,
                );
                let drag_resp = ui.interact(
                    bar,
                    ui.id().with("window_drag"),
                    Sense::click_and_drag(),
                );
                if drag_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if drag_resp.double_clicked() {
                    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                ui.painter()
                    .hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0, p.border));

                let right = bar.right() - 7.0;
                let win_btn_size = egui::vec2(24.0, 24.0);
                let close_rect = Rect::from_min_size(
                    egui::pos2(right - win_btn_size.x, bar.top() + 7.0),
                    win_btn_size,
                );
                let max_rect = Rect::from_min_size(
                    egui::pos2(close_rect.left() - 7.0 - win_btn_size.x, bar.top() + 7.0),
                    win_btn_size,
                );
                let min_rect = Rect::from_min_size(
                    egui::pos2(max_rect.left() - 7.0 - win_btn_size.x, bar.top() + 7.0),
                    win_btn_size,
                );
                let menu_w = 28.0;
                let menu_btn_rect = Rect::from_min_size(
                    egui::pos2(min_rect.left() - 10.0 - menu_w, bar.top() + 6.0),
                    egui::vec2(menu_w, 26.0),
                );
                menu_rect = menu_btn_rect;
                let tr_font = FontId::proportional(12.5);
                let tr_measure = theme::layout_no_wrap(ui, "译", tr_font, p.fg);
                let tr_w = (tr_measure.size().x + 20.0).max(20.0);
                let translate_rect = Rect::from_min_size(
                    egui::pos2(menu_btn_rect.left() - 2.0 - tr_w, bar.top() + 6.0),
                    egui::vec2(tr_w, 26.0),
                );
                let plus_rect = Rect::from_min_size(
                    egui::pos2(translate_rect.left() - 2.0 - 30.0, bar.top() + 6.0),
                    egui::vec2(30.0, 26.0),
                );
                let tabs_rect = Rect::from_min_max(
                    egui::pos2(bar.left() + 6.0, bar.top()),
                    egui::pos2((plus_rect.left() - 2.0).max(bar.left() + 6.0), bar.bottom()),
                );

                if tabs_rect.width() > 1.0 {
                    ui.scope_builder(egui::UiBuilder::new().max_rect(tabs_rect), |ui| {
                        ScrollArea::horizontal()
                            .id_salt("tabs_scroll")
                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.set_height(38.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing = egui::vec2(2.0, 0.0);
                                    for (index, tab) in self.tabs.iter().enumerate() {
                                        let tab_id = tab.id;
                                        let name = tab.name.clone();
                                        let dirty = tab.dirty;
                                        let selected = index == active;
                                        let title = tab
                                            .path
                                            .as_ref()
                                            .map(|path| path.to_string_lossy().to_string())
                                            .unwrap_or_else(|| name.clone());
                                        let tab_font = FontId::proportional(13.0);
                                        let max_name_w = if dirty { 159.0 } else { 169.0 };
                                        let measure = theme::layout_no_wrap(ui, &name, tab_font.clone(), p.fg);
                                        let name_w = measure.size().x.min(max_name_w);
                                        let dirty_w = if dirty { 10.0 } else { 0.0 };
                                        let tab_w = (12.0 + name_w + dirty_w + 6.0 + 17.0 + 6.0)
                                            .clamp(40.0, 210.0);
                                        let (alloc_rect, _) = ui.allocate_exact_size(
                                            egui::vec2(tab_w, 38.0),
                                            Sense::hover(),
                                        );
                                        let tab_rect = Rect::from_min_max(
                                            egui::pos2(alloc_rect.left(), alloc_rect.top() + 6.0),
                                            egui::pos2(alloc_rect.right(), alloc_rect.bottom()),
                                        );
                                        let close_rect = Rect::from_min_size(
                                            egui::pos2(
                                                tab_rect.right() - 6.0 - 17.0,
                                                tab_rect.center().y - 8.5,
                                            ),
                                            egui::vec2(17.0, 17.0),
                                        );
                                        let tab_resp = ui.interact(
                                            tab_rect,
                                            ui.id().with(("tab", tab_id)),
                                            Sense::click(),
                                        );
                                        let tab_resp = tab_resp.on_hover_text(title);
                                        let close_resp = ui.interact(
                                            close_rect,
                                            ui.id().with(("tab_close", tab_id)),
                                            Sense::click(),
                                        );
                                        let tab_hover = tab_resp.hovered() || close_resp.hovered();
                                        let bg = if selected {
                                            p.tab_active_bg
                                        } else if tab_hover {
                                            p.tab_hover
                                        } else {
                                            Color32::TRANSPARENT
                                        };
                                        if bg != Color32::TRANSPARENT {
                                            ui.painter().rect_filled(
                                                tab_rect,
                                                CornerRadius {
                                                    nw: 7,
                                                    ne: 7,
                                                    sw: 0,
                                                    se: 0,
                                                },
                                                bg,
                                            );
                                        }
                                        let text_color = if selected || tab_hover {
                                            p.fg
                                        } else {
                                            p.muted
                                        };
                                        let name_galley = theme::elide(
                                            ui,
                                            &name,
                                            tab_font,
                                            text_color,
                                            max_name_w,
                                        );
                                        let name_pos = egui::pos2(
                                            tab_rect.left() + 12.0,
                                            tab_rect.center().y - name_galley.size().y / 2.0,
                                        );
                                        ui.painter().galley(
                                            name_pos,
                                            name_galley.clone(),
                                            text_color,
                                        );
                                        if dirty {
                                            let dot = egui::pos2(
                                                name_pos.x + name_galley.size().x + 5.0 + 2.5,
                                                tab_rect.center().y + 2.0,
                                            );
                                            ui.painter().circle_filled(dot, 2.2, p.accent);
                                        }
                                        if selected || tab_hover {
                                            if close_resp.hovered() {
                                                ui.painter().rect_filled(
                                                    close_rect,
                                                    CornerRadius::same(4),
                                                    p.tab_hover,
                                                );
                                            }
                                            let close_color = if close_resp.hovered() {
                                                p.fg
                                            } else {
                                                p.muted
                                            };
                                            let close_galley = theme::layout_no_wrap(
                                                ui,
                                                "×",
                                                FontId::proportional(15.0),
                                                close_color,
                                            );
                                            let close_pos =
                                                close_rect.center() - close_galley.size() / 2.0;
                                            ui.painter().galley(
                                                close_pos,
                                                close_galley,
                                                close_color,
                                            );
                                        }
                                        let middle_clicked = ui.input(|i| {
                                            i.pointer.button_clicked(egui::PointerButton::Middle)
                                                && i.pointer
                                                    .interact_pos()
                                                    .is_some_and(|pos| tab_rect.contains(pos))
                                        });
                                        if close_resp.clicked() || middle_clicked {
                                            close_tab = Some(tab_id);
                                        } else if tab_resp.clicked() {
                                            clicked_tab = Some(tab_id);
                                        }
                                    }
                                });
                            });
                    });
                }

                let plus_resp = paint_bar_button(
                    ui,
                    plus_rect,
                    ui.id().with("top_new_tab"),
                    "＋",
                    15.0,
                    false,
                    p,
                );
                if plus_resp.on_hover_text(new_tooltip).clicked() {
                    menu_action = Some("new");
                }
                let translate_resp = paint_bar_button(
                    ui,
                    translate_rect,
                    ui.id().with("top_translate"),
                    "译",
                    12.5,
                    self.panel_visible,
                    p,
                );
                if translate_resp.on_hover_text(translate_tooltip).clicked() {
                    toggle_translate = true;
                }
                let menu_resp = paint_bar_button(
                    ui,
                    menu_btn_rect,
                    ui.id().with("top_menu"),
                    "⋯",
                    15.0,
                    self.menu_open,
                    p,
                );
                if menu_resp.on_hover_text(menu_tooltip).clicked() {
                    menu_clicked = true;
                }

                let min_resp = paint_window_button(
                    ui,
                    min_rect,
                    ui.id().with("window_min"),
                    WindowButtonKind::Minimize,
                    p,
                );
                if min_resp
                    .on_hover_text(self.t("最小化", "Minimize"))
                    .clicked()
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
                let maximized = self.window_state.maximized;
                let max_resp = paint_window_button(
                    ui,
                    max_rect,
                    ui.id().with("window_max"),
                    if maximized {
                        WindowButtonKind::Restore
                    } else {
                        WindowButtonKind::Maximize
                    },
                    p,
                );
                if max_resp
                    .on_hover_text(if maximized {
                        self.t("还原", "Restore")
                    } else {
                        self.t("最大化", "Maximize")
                    })
                    .clicked()
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
                let close_resp = paint_window_button(
                    ui,
                    close_rect,
                    ui.id().with("window_close"),
                    WindowButtonKind::Close,
                    p,
                );
                if close_resp
                    .on_hover_text(self.t("关闭", "Close"))
                    .clicked()
                {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });

        if menu_clicked {
            self.menu_open = !self.menu_open;
        }

        if self.menu_open {
            let menu_w = 244.0;
            let screen = ctx.screen_rect();
            let menu_max_h = 620.0f32.min((screen.height() - 60.0).max(160.0));
            let mut pos = egui::pos2(menu_rect.right() - menu_w, menu_rect.bottom() + 4.0);
            pos.x = pos
                .x
                .clamp(screen.left() + 6.0, (screen.right() - menu_w - 6.0).max(screen.left() + 6.0));
            pos.y = pos.y.min((screen.bottom() - menu_max_h - 6.0).max(screen.top() + 6.0));
            let item_w = menu_w - 12.0;
            let mut close_menu = false;
            let clicked_item = |ui: &mut Ui, id: &'static str, label: &str, shortcut: &str, action: &'static str, close: &mut bool, chosen: &mut Option<&'static str>| {
                if theme::menu_item(ui, id, label, shortcut, item_w).clicked() {
                    *chosen = Some(action);
                    *close = true;
                }
            };
            let area = egui::Area::new(egui::Id::new("app_menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .default_size(egui::vec2(menu_w, menu_max_h))
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(p.bg)
                        .stroke(Stroke::new(1.0, p.border))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::same(6))
                        .shadow(egui::epaint::Shadow {
                            offset: [0, 4],
                            blur: 16,
                            spread: 0,
                            color: Color32::from_black_alpha(40),
                        })
                        .show(ui, |ui| {
                            ui.set_width(item_w);
                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 2.0);
                            ScrollArea::vertical()
                                .id_salt("app_menu_scroll")
                                .max_height((screen.height() - 100.0).max(140.0))
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                            ui.set_width(item_w);
                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 2.0);
                            let sep = |ui: &mut Ui| {
                                ui.add_space(4.0);
                                let rect = ui.available_rect_before_wrap();
                                ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0, p.border));
                                ui.add_space(4.0);
                            };
                            clicked_item(ui, "menu_new", if zh { "新建" } else { "New" }, theme::shortcut_label("⌘N", "Ctrl+N"), "new", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_open", if zh { "打开…" } else { "Open…" }, theme::shortcut_label("⌘O", "Ctrl+O"), "open", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_save", if zh { "保存" } else { "Save" }, theme::shortcut_label("⌘S", "Ctrl+S"), "save", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_save_as", if zh { "另存为…" } else { "Save As…" }, theme::shortcut_label("⇧⌘S", "Ctrl+Shift+S"), "save-as", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_close_tab", if zh { "关闭标签" } else { "Close Tab" }, theme::shortcut_label("⌘W", "Ctrl+W"), "close-tab", &mut close_menu, &mut menu_action);
                            sep(ui);
                            clicked_item(ui, "menu_undo", if zh { "撤销" } else { "Undo" }, theme::shortcut_label("⌘Z", "Ctrl+Z"), "undo", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_redo", if zh { "重做" } else { "Redo" }, theme::shortcut_label("⇧⌘Z", "Ctrl+Y"), "redo", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_cut", if zh { "剪切" } else { "Cut" }, theme::shortcut_label("⌘X", "Ctrl+X"), "cut", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_copy", if zh { "复制" } else { "Copy" }, theme::shortcut_label("⌘C", "Ctrl+C"), "copy", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_paste", if zh { "粘贴" } else { "Paste" }, theme::shortcut_label("⌘V", "Ctrl+V"), "paste", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_select_all", if zh { "全选" } else { "Select All" }, theme::shortcut_label("⌘A", "Ctrl+A"), "select-all", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_find", if zh { "查找" } else { "Find" }, theme::shortcut_label("⌘F", "Ctrl+F"), "find", &mut close_menu, &mut menu_action);
                            sep(ui);
                            clicked_item(ui, "menu_zoom_in", if zh { "放大字号" } else { "Zoom In" }, theme::shortcut_label("⌘=", "Ctrl+="), "zoom-in", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_zoom_out", if zh { "缩小字号" } else { "Zoom Out" }, theme::shortcut_label("⌘-", "Ctrl+-"), "zoom-out", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_zoom_reset", if zh { "重置字号" } else { "Reset Zoom" }, theme::shortcut_label("⌘0", "Ctrl+0"), "zoom-reset", &mut close_menu, &mut menu_action);
                            sep(ui);
                            clicked_item(ui, "menu_translate", if zh { "翻译" } else { "Translate" }, theme::shortcut_label("⇧⌘T", "Ctrl+Shift+T"), "translate", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_retranslate", if zh { "重新翻译" } else { "Translate Again" }, theme::shortcut_label("⇧⌘R", "Ctrl+Shift+R"), "retranslate", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_audit", if zh { "AI 审计" } else { "AI Audit" }, theme::shortcut_label("⇧⌘A", "Ctrl+Shift+A"), "audit", &mut close_menu, &mut menu_action);
                            clicked_item(ui, "menu_settings", if zh { "设置" } else { "Settings" }, theme::shortcut_label("⌘,", "Ctrl+,"), "settings", &mut close_menu, &mut menu_action);
                            sep(ui);
                            clicked_item(ui, "menu_quit", if zh { "退出" } else { "Quit" }, "", "quit", &mut close_menu, &mut menu_action);
                            sep(ui);
                            clicked_item(ui, "menu_about", if zh { "关于 Yiji" } else { "About Yiji" }, "", "about", &mut close_menu, &mut menu_action);
                                });
                        });
                });
            let area_rect = area.response.rect;
            let clicked_outside = ctx.input(|i| i.pointer.any_click())
                && ctx.input(|i| i.pointer.interact_pos()).is_some_and(|pos| {
                    !area_rect.contains(pos) && !menu_rect.contains(pos)
                });
            if close_menu
                || clicked_outside
                || ctx.input(|i| i.key_pressed(egui::Key::Escape))
            {
                self.menu_open = false;
            }
        }

        if let Some(action) = menu_action {
            self.handle_menu_action(ctx, action);
        }
        if let Some(id) = clicked_tab {
            self.activate_tab(id);
        }
        if let Some(id) = close_tab {
            self.close_tab_request(id);
        }
        if toggle_translate {
            self.toggle_panel();
        }
    }

    fn edit_state(&self, ctx: &egui::Context) -> (egui::Id, egui::widgets::text_edit::TextEditState, egui::text::CCursorRange) {
        let tab = self.active_tab();
        let id = egui::Id::new(("yiji_editor", tab.map(|t| t.id).unwrap_or(0)));
        let state = egui::widgets::text_edit::TextEditState::load(ctx, id)
            .unwrap_or_default();
        let cursor = state.cursor.char_range().unwrap_or_else(|| {
            let max_chars = tab.map(|t| t.content.chars().count()).unwrap_or(0);
            egui::text::CCursorRange::one(egui::text::CCursor::new(
                self.cursor_index.min(max_chars),
            ))
        });
        (id, state, cursor)
    }

    fn edit_undo_redo(&mut self, ctx: &egui::Context, redo: bool) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let (id, mut state, cursor) = self.edit_state(ctx);
        let current = (cursor, tab.content.clone());
        let mut undoer = state.undoer();
        let result = if redo {
            undoer.redo(&current).cloned()
        } else {
            undoer.undo(&current).cloned()
        };
        state.set_undoer(undoer);
        let Some((new_range, new_text)) = result else { return };
        if let Some(tab) = self.tabs.get_mut(self.active) {
            if tab.content != new_text {
                tab.content = new_text;
                tab.rev = tab.rev.wrapping_add(1);
                tab.dirty = true;
                if self.panel_visible && !self.find_open {
                    self.retranslate_at = Some(Instant::now() + Duration::from_millis(1200));
                }
                self.mark_session_changed();
            }
        }
        state.cursor.set_char_range(Some(new_range));
        state.store(ctx, id);
        self.cursor_index = new_range.primary.index;
        self.pending_focus_editor = true;
    }

    fn edit_select_all(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let chars = tab.content.chars().count();
        let (id, mut state, _) = self.edit_state(ctx);
        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
            egui::text::CCursor::new(0),
            egui::text::CCursor::new(chars),
        )));
        state.store(ctx, id);
        self.cursor_index = chars;
        self.pending_focus_editor = true;
    }

    fn edit_cut_copy(&mut self, ctx: &egui::Context, cut: bool) {
        let Some(tab) = self.tabs.get(self.active) else { return };
        let (id, mut state, cursor) = self.edit_state(ctx);
        let sorted = cursor.sorted();
        let start_char = sorted[0].index.min(tab.content.chars().count());
        let end_char = sorted[1].index.min(tab.content.chars().count());
        let start_b = theme::byte_index_at_char(&tab.content, start_char);
        let end_b = theme::byte_index_at_char(&tab.content, end_char);
        if start_b < end_b {
            ctx.copy_text(tab.content[start_b..end_b].to_string());
        }
        if cut && start_b < end_b {
            let new_range = egui::text::CCursorRange::one(egui::text::CCursor::new(start_char));
            let mut undoer = state.undoer();
            undoer.add_undo(&(cursor, tab.content.clone()));
            state.set_undoer(undoer);
            if let Some(tab) = self.tabs.get_mut(self.active) {
                tab.content.replace_range(start_b..end_b, "");
                tab.rev = tab.rev.wrapping_add(1);
                tab.dirty = true;
                if self.panel_visible && !self.find_open {
                    self.retranslate_at = Some(Instant::now() + Duration::from_millis(1200));
                }
                self.mark_session_changed();
            }
            state.cursor.set_char_range(Some(new_range));
            state.store(ctx, id);
            self.cursor_index = start_char;
        }
        self.pending_focus_editor = true;
    }

    pub fn handle_menu_action(&mut self, ctx: &egui::Context, action: &str) {
        match action {
            "new" => self.new_tab(),
            "open" => self.launch_open_dialog(),
            "save" => {
                let index = self.active;
                self.save_tab(index, false);
            }
            "save-as" => {
                let index = self.active;
                self.save_tab(index, true);
            }
            "close-tab" => {
                if let Some(id) = self.active_tab().map(|tab| tab.id) {
                    self.close_tab_request(id);
                }
            }
            "quit" => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            "undo" => self.edit_undo_redo(ctx, false),
            "redo" => self.edit_undo_redo(ctx, true),
            "select-all" => self.edit_select_all(ctx),
            "cut" | "copy" => self.edit_cut_copy(ctx, action == "cut"),
            "paste" => {
                self.pending_focus_editor = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
            }
            "find" => {
                self.find_open = true;
                self.find_focus = true;
            }
            "zoom-in" => self.zoom(1.0),
            "zoom-out" => self.zoom(-1.0),
            "zoom-reset" => self.zoom_reset(),
            "translate" => self.toggle_panel(),
            "retranslate" => {
                if self.panel_visible {
                    self.start_translation();
                }
            }
            "audit" => self.open_audit(),
            "settings" => self.open_settings(),
            "about" => {
                let body = self.t(
                    "Yiji 是一个极简记事本，带 AI 翻译。",
                    "Yiji is a minimal notepad with AI translation.",
                );
                self.show_toast(format!("Yiji {} — {}", env!("CARGO_PKG_VERSION"), body));
            }
            _ => {}
        }
    }

    pub fn side_panel(&mut self, ctx: &egui::Context, pending_panel: Option<f32>) {
        let p = theme::palette_ctx(ctx);
        let mut clicked_block: Option<usize> = None;
        let mut raw_blocks: Vec<(f32, f32)> = Vec::new();
        let mut panel_offset = 0.0f32;
        let mut panel_max = 0.0f32;
        let font_size = self.font_size;
        let zh = self.lang == Lang::Zh;
        let panel_message = self.panel_message.clone();
        let screen_w = ctx.screen_rect().width();
        let default_panel_width = (screen_w * 0.38).max(280.0);
        let max_panel_width = (screen_w * 0.62).max(280.0);
        let line_height = font_size * 1.78;

        egui::SidePanel::right("translation_side")
            .resizable(true)
            .default_width(default_panel_width)
            .width_range(280.0..=max_panel_width)
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin {
                        left: 0,
                        right: 8,
                        top: 0,
                        bottom: 0,
                    }),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect();
                ui.painter().vline(
                    panel_rect.left() + 0.5,
                    panel_rect.y_range(),
                    Stroke::new(1.0, p.border),
                );
                let mut scroll = ScrollArea::vertical()
                    .id_salt("translation_scroll")
                    .auto_shrink([false, false]);
                if let Some(offset) = pending_panel {
                    scroll = scroll.vertical_scroll_offset(offset);
                }
                let blocks = &self.panel_blocks;
                let error_tip = self.t("这一段翻译失败", "This block failed to translate");
                let out = scroll.show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(Margin {
                            left: 44,
                            right: 44,
                            top: 26,
                            bottom: 120,
                        })
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width().max(120.0));
                            if blocks.is_empty() {
                                let msg = if panel_message.is_empty() {
                                    if zh { "这里没有可翻译的内容。" } else { "Nothing to translate here." }
                                } else {
                                    panel_message.as_str()
                                };
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(msg)
                                            .font(FontId::proportional(font_size))
                                            .color(p.muted)
                                            .line_height(Some(line_height)),
                                    )
                                    .wrap(),
                                );
                            } else {
                                // Render all translation blocks in one selectable label. Egui's
                                // cross-widget text selection drops the selection when one end
                                // scrolls out of view; a single galley keeps drag-selection alive
                                // while wheel-scrolling the panel.
                                let mut text = String::new();
                                let mut sections: Vec<egui::text::LayoutSection> = Vec::new();
                                let mut block_spans: Vec<(usize, usize)> =
                                    Vec::with_capacity(blocks.len());
                                let mut block_texts: Vec<String> = Vec::with_capacity(blocks.len());
                                let mut char_pos = 0usize;
                                for (index, block) in blocks.iter().enumerate() {
                                    let color = match block.state {
                                        BlockUiState::Pending | BlockUiState::Streaming => p.muted,
                                        BlockUiState::Done | BlockUiState::Error => p.fg,
                                    };
                                    let block_text =
                                        if matches!(block.state, BlockUiState::Streaming)
                                            && block.translated.is_empty()
                                        {
                                            " ".to_string()
                                        } else {
                                            block.display_text().to_string()
                                        };
                                    let start_char = char_pos;
                                    let start_byte = text.len();
                                    text.push_str(&block_text);
                                    char_pos += block_text.chars().count();
                                    let end_char = char_pos;
                                    if index + 1 < blocks.len() {
                                        text.push_str("\n\n");
                                        char_pos += 2;
                                    }
                                    let end_byte = text.len();
                                    sections.push(egui::text::LayoutSection {
                                        leading_space: 0.0,
                                        byte_range: start_byte..end_byte,
                                        format: egui::text::TextFormat {
                                            font_id: FontId::proportional(font_size),
                                            color,
                                            line_height: Some(line_height),
                                            ..Default::default()
                                        },
                                    });
                                    block_spans.push((start_char, end_char));
                                    block_texts.push(block_text);
                                }
                                let mut job = egui::text::LayoutJob::default();
                                job.text = text;
                                job.wrap = egui::text::TextWrapping {
                                    max_width: ui.available_width(),
                                    ..Default::default()
                                };
                                job.break_on_newline = true;
                                job.sections = sections;
                                let galley = ui.fonts(|f| f.layout_job(job));
                                let label =
                                    egui::Label::new(egui::WidgetText::Galley(galley.clone()))
                                        .selectable(true)
                                        .sense(Sense::click());
                                let response = ui.add(label);
                                let x_range = response.rect.x_range();
                                let mut block_rects: Vec<Rect> = Vec::with_capacity(blocks.len());
                                for &(start_char, end_char) in &block_spans {
                                    let top_rel = galley
                                        .pos_from_ccursor(egui::text::CCursor::new(start_char))
                                        .min
                                        .y;
                                    let bottom_rel = galley
                                        .pos_from_ccursor(egui::text::CCursor::new(end_char))
                                        .max
                                        .y;
                                    let top = response.rect.top() + top_rel;
                                    let bottom = (response.rect.top() + bottom_rel).max(top + 1.0);
                                    block_rects.push(Rect::from_min_max(
                                        egui::pos2(x_range.min, top),
                                        egui::pos2(x_range.max, bottom),
                                    ));
                                }
                                let block_at_y = |y: f32| -> usize {
                                    let mut best = 0usize;
                                    let mut best_dist = f32::INFINITY;
                                    for (i, rect) in block_rects.iter().enumerate() {
                                        let dist = if y < rect.top() {
                                            rect.top() - y
                                        } else if y > rect.bottom() {
                                            y - rect.bottom()
                                        } else {
                                            0.0
                                        };
                                        if dist < best_dist {
                                            best_dist = dist;
                                            best = i;
                                        }
                                    }
                                    best
                                };
                                for (index, block) in blocks.iter().enumerate() {
                                    if matches!(block.state, BlockUiState::Error) {
                                        paint_dotted_underline(ui, block_rects[index], p.muted);
                                    }
                                    raw_blocks.push((
                                        block_rects[index].top(),
                                        block_rects[index].bottom(),
                                    ));
                                }
                                if response.hovered() {
                                    if let Some(pos) = response.hover_pos() {
                                        let hovered = block_at_y(pos.y);
                                        if matches!(blocks[hovered].state, BlockUiState::Error) {
                                            let _ = response.clone().on_hover_text(error_tip);
                                        }
                                    }
                                }
                                let context_id = ui.id().with("translation_context_block");
                                if response.secondary_clicked() {
                                    if let Some(pos) = response.interact_pointer_pos() {
                                        let index = block_at_y(pos.y);
                                        ui.memory_mut(|m| {
                                            m.data.insert_temp(context_id, index);
                                        });
                                    }
                                }
                                if response.clicked() {
                                    if let Some(pos) = response.interact_pointer_pos() {
                                        clicked_block = Some(block_at_y(pos.y));
                                    }
                                }
                                let menu_index = ui
                                    .memory(|m| m.data.get_temp::<usize>(context_id))
                                    .unwrap_or(0)
                                    .min(blocks.len().saturating_sub(1));
                                response.context_menu(|ui| {
                                    let menu_w = 132.0;
                                    ui.set_width(menu_w);
                                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 2.0);
                                    let menu_text = block_texts
                                        .get(menu_index)
                                        .map(String::as_str)
                                        .unwrap_or("");
                                    let can_copy = !menu_text.trim().is_empty();
                                    let has_multiple = blocks.len() > 1;
                                    if can_copy
                                        && theme::menu_item_enabled(
                                            ui,
                                            "ctx_copy_block",
                                            if zh { "复制" } else { "Copy" },
                                            "",
                                            menu_w,
                                            can_copy,
                                        )
                                        .clicked()
                                    {
                                        ui.ctx().copy_text(menu_text.to_string());
                                        ui.close_menu();
                                    }
                                    if has_multiple {
                                        let can_copy_all = block_texts
                                            .iter()
                                            .any(|text| !text.trim().is_empty());
                                        if can_copy_all
                                            && theme::menu_item_enabled(
                                                ui,
                                                "ctx_copy_all_blocks",
                                                if zh { "复制全部" } else { "Copy All" },
                                                "",
                                                menu_w,
                                                can_copy_all,
                                            )
                                            .clicked()
                                        {
                                            ui.ctx().copy_text(block_texts.join("\n\n"));
                                            ui.close_menu();
                                        }
                                    }
                                });
                            }
                        });
                });
                panel_offset = out.state.offset.y;
                panel_max = (out.content_size.y - out.inner_rect.height()).max(0.0);
                let inner_top = out.inner_rect.top();
                self.sync.panel_blocks = raw_blocks
                    .iter()
                    .map(|(top, bottom)| {
                        (
                            top - inner_top + panel_offset,
                            bottom - inner_top + panel_offset,
                        )
                    })
                    .collect();
                self.frame_panel_offset = panel_offset;
                self.panel_max = panel_max;
            });

        if let Some(index) = clicked_block {
            if let Some(block) = self.panel_blocks.get(index) {
                self.pending_jump_line = Some(block.line);
                self.pending_focus_editor = true;
                ctx.request_repaint();
            }
        }
    }

    pub fn central_editor(&mut self, ctx: &egui::Context, pending_editor: Option<f32>) {
        let p = theme::palette_ctx(ctx);
        let Some(active) = self.tabs.get(self.active).map(|_| self.active) else {
            return;
        };
        let font_size = self.font_size;
        let zh = self.lang == Lang::Zh;
        let old_cursor_index = self.cursor_index;
        let mut caret_activity = self.caret_activity;
        let blocks_meta: Vec<(usize, usize)> = self
            .panel_blocks
            .iter()
            .map(|block| (block.char_start, block.char_end))
            .collect();
        let mut find_open = self.find_open;
        let mut find_query = self.find_query.clone();
        let mut find_focus = self.find_focus;
        self.find_focus = false;
        let mut find_jump = self.find_jump.take();
        let mut find_current = self.find_current;
        let mut find_cache_tab = self.find_cache_tab;
        let mut find_cache_rev = self.find_cache_rev;
        let mut find_cache_query = std::mem::take(&mut self.find_cache_query);
        let mut find_cache_matches = std::mem::take(&mut self.find_cache_matches);
        let mut pending_jump_line = self.pending_jump_line.take();
        let mut pending_focus_editor = self.pending_focus_editor;
        self.pending_focus_editor = false;
        let raw_screen: Vec<(f32, f32)>;
        let edit_changed: bool;
        let cursor_index: usize;
        let editor_offset: f32;
        let editor_max: f32;
        let inner_top: f32;

        {
            let Some(tab) = self.tabs.get_mut(active) else { return };
            let editor_id = egui::Id::new(("yiji_editor", tab.id));
            let mut edit_response = None;
            let mut scroll_offset_value = 0.0f32;
            let mut scroll_max_value = 0.0f32;
            let mut inner_top_value = 0.0f32;
            let mut cursor_value = old_cursor_index;
            let mut screen_values: Vec<(f32, f32)> = Vec::new();
            let line_height = font_size * 1.78;
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(Color32::TRANSPARENT)
                        .inner_margin(Margin {
                            left: 0,
                            right: 8,
                            top: 0,
                            bottom: 0,
                        }),
                )
                .show(ctx, |ui| {
                    // CodeMirror-style search panel inside the editor pane.
                    if find_open {
                        let mut query_changed = false;
                        refresh_find_cache(
                            tab.id,
                            tab.rev,
                            &tab.content,
                            &find_query,
                            &mut find_cache_tab,
                            &mut find_cache_rev,
                            &mut find_cache_query,
                            &mut find_cache_matches,
                        );
                        let match_count = find_cache_matches.len();
                        egui::TopBottomPanel::top("editor_find_bar")
                            .exact_height(48.0)
                            .frame(
                                egui::Frame::new()
                                    .fill(Color32::TRANSPARENT)
                                    .inner_margin(Margin::symmetric(10, 7)),
                            )
                            .show_separator_line(false)
                            .show_inside(ui, |ui| {
                                let panel_rect = ui.max_rect();
                                let card_w = (panel_rect.width() - 2.0)
                                    .clamp(240.0, 400.0)
                                    .min(panel_rect.width());
                                let card_h = panel_rect.height().min(34.0);
                                let card_rect = Rect::from_min_size(
                                    egui::pos2(
                                        panel_rect.right() - card_w,
                                        panel_rect.center().y - card_h * 0.5,
                                    ),
                                    egui::vec2(card_w, card_h),
                                );
                                let inner_rect = card_rect.shrink2(egui::vec2(10.0, 5.0));
                                let inner_w = inner_rect.width();
                                let focused = std::cell::Cell::new(false);
                                let shadow = egui::epaint::Shadow {
                                    offset: [0, 2],
                                    blur: 12,
                                    spread: 0,
                                    color: Color32::from_black_alpha(18),
                                };
                                ui.painter()
                                    .add(shadow.as_shape(card_rect, CornerRadius::same(10)));
                                ui.painter().rect(
                                    card_rect,
                                    CornerRadius::same(10),
                                    p.bg,
                                    Stroke::new(1.0, p.border),
                                    egui::StrokeKind::Inside,
                                );
                                ui.scope_builder(
                                    egui::UiBuilder::new()
                                        .max_rect(inner_rect)
                                        .layout(Layout::left_to_right(Align::Center)),
                                    |ui| {
                                        ui.horizontal_centered(|ui| {
                                                        ui.spacing_mut().item_spacing =
                                                            egui::vec2(4.0, 0.0);
                                                        let (icon_rect, _) = ui.allocate_exact_size(
                                                            egui::vec2(16.0, 24.0),
                                                            Sense::hover(),
                                                        );
                                                        paint_search_glyph(ui, icon_rect, p.muted);
                                                        let input_w = (inner_w
                                                            - 16.0
                                                            - 44.0
                                                            - 24.0 * 3.0
                                                            - 4.0 * 5.0)
                                                            .max(80.0);
                                                        let input_id =
                                                            egui::Id::new("find_query_input");
                                                        let mut layouter =
                                                            |ui: &Ui,
                                                             text: &str,
                                                             wrap_width: f32| {
                                                                theme::layout_text(
                                                                    ui,
                                                                    text,
                                                                    wrap_width,
                                                                    FontId::proportional(12.5),
                                                                    p.fg,
                                                                    12.5 * 1.4,
                                                                )
                                                            };
                                                        let (input_resp, menu_changed) = ui
                                                            .allocate_ui_with_layout(
                                                                egui::vec2(input_w, 24.0),
                                                                Layout::left_to_right(
                                                                    Align::Center,
                                                                ),
                                                                |ui| {
                                                                    ui.set_width(input_w);
                                                                    let output =
                                                                        TextEdit::singleline(
                                                                            &mut find_query,
                                                                        )
                                                                        .id(input_id)
                                                                        .frame(false)
                                                                        .margin(Margin::ZERO)
                                                                        .font(
                                                                            FontId::proportional(
                                                                                12.5,
                                                                            ),
                                                                        )
                                                                        .text_color(p.fg)
                                                                        .hint_text(
                                                                            RichText::new(
                                                                                if zh {
                                                                                    "查找"
                                                                                } else {
                                                                                    "Find"
                                                                                },
                                                                            )
                                                                            .size(12.5)
                                                                            .color(p.muted),
                                                                        )
                                                                        .desired_width(
                                                                            f32::INFINITY,
                                                                        )
                                                                        .layouter(&mut layouter)
                                                                        .show(ui);
                                                                    let menu =
                                                                        theme::text_edit_context_menu(
                                                                            &output,
                                                                            &mut find_query,
                                                                            zh,
                                                                            false,
                                                                        );
                                                                    (
                                                                        output.response,
                                                                        menu.changed,
                                                                    )
                                                                },
                                                            )
                                                            .inner;
                                                        if find_focus {
                                                            input_resp.request_focus();
                                                            find_focus = false;
                                                        }
                                                        if input_resp.changed() || menu_changed
                                                        {
                                                            query_changed = true;
                                                        }
                                                        let count_text = if find_query.is_empty()
                                                        {
                                                            String::new()
                                                        } else if match_count == 0 {
                                                            if zh {
                                                                "无结果".into()
                                                            } else {
                                                                "No results".into()
                                                            }
                                                        } else {
                                                            format!(
                                                                "{}/{}",
                                                                find_current.min(
                                                                    match_count
                                                                        .saturating_sub(1)
                                                                ) + 1,
                                                                match_count
                                                            )
                                                        };
                                                        ui.allocate_ui_with_layout(
                                                            egui::vec2(44.0, 24.0),
                                                            Layout::right_to_left(Align::Center),
                                                            |ui| {
                                                                if !count_text.is_empty() {
                                                                    ui.label(
                                                                        RichText::new(count_text)
                                                                            .size(11.5)
                                                                            .color(p.muted),
                                                                    );
                                                                }
                                                            },
                                                        );
                                                        let has_matches = match_count > 0;
                                                        if paint_search_button(
                                                            ui,
                                                            SearchButtonKind::Previous,
                                                            has_matches,
                                                            p,
                                                        )
                                                        .on_hover_text(if zh {
                                                            "上一个"
                                                        } else {
                                                            "Previous"
                                                        })
                                                        .clicked()
                                                            && has_matches
                                                        {
                                                            find_jump = Some(-1);
                                                        }
                                                        if paint_search_button(
                                                            ui,
                                                            SearchButtonKind::Next,
                                                            has_matches,
                                                            p,
                                                        )
                                                        .on_hover_text(if zh {
                                                            "下一个"
                                                        } else {
                                                            "Next"
                                                        })
                                                        .clicked()
                                                            && has_matches
                                                        {
                                                            find_jump = Some(1);
                                                        }
                                                        if paint_search_button(
                                                            ui,
                                                            SearchButtonKind::Close,
                                                            true,
                                                            p,
                                                        )
                                                        .on_hover_text(if zh {
                                                            "关闭"
                                                        } else {
                                                            "Close"
                                                        })
                                                        .clicked()
                                                        {
                                                            find_open = false;
                                                            pending_focus_editor = true;
                                                        }
                                                        let (esc, enter, shift_enter) =
                                                            ui.input(|i| {
                                                                (
                                                                    i.key_pressed(
                                                                        egui::Key::Escape,
                                                                    ),
                                                                    i.key_pressed(
                                                                        egui::Key::Enter,
                                                                    ),
                                                                    i.modifiers.shift,
                                                                )
                                                            });
                                                        let input_focused =
                                                            input_resp.has_focus()
                                                                || ui.memory(|m| {
                                                                    m.focused() == Some(input_id)
                                                                });
                                                        if esc && input_focused {
                                                            find_open = false;
                                                            pending_focus_editor = true;
                                                        } else if enter && input_focused {
                                                            find_jump = Some(if shift_enter {
                                                                -1
                                                            } else {
                                                                1
                                                            });
                                                        }
                                                        focused.set(input_focused);
                                        });
                                    },
                                );
                                if focused.get() {
                                    ui.painter().rect_stroke(
                                        card_rect,
                                        CornerRadius::same(10),
                                        Stroke::new(1.0, p.accent),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                            });
                        if query_changed {
                            find_current = usize::MAX;
                            find_jump = Some(1);
                            refresh_find_cache(
                                tab.id,
                                tab.rev,
                                &tab.content,
                                &find_query,
                                &mut find_cache_tab,
                                &mut find_cache_rev,
                                &mut find_cache_query,
                                &mut find_cache_matches,
                            );
                        }
                    }

                    let matches: &[(usize, usize)] = if find_open && !find_query.is_empty() {
                        &find_cache_matches
                    } else {
                        &[]
                    };
                    let editor_state = egui::TextEdit::load_state(ui.ctx(), editor_id);
                    let mut scroll_request: Option<f32> = pending_editor;
                    let mut apply_selection: Option<(usize, usize, bool)> = None;
                    if let Some(line) = pending_jump_line.take() {
                        let start_char = line_start_char(&tab.content, line);
                        apply_selection = Some((start_char, start_char, true));
                        let approximated = ((line.saturating_sub(1) as f32) * line_height + 26.0 - 80.0).max(0.0);
                        scroll_request = Some(approximated);
                        find_current = usize::MAX;
                    }
                    if find_open {
                        if let Some(dir) = find_jump.take() {
                            if !matches.is_empty() {
                                let len = matches.len();
                                let next = if find_current == usize::MAX || find_current >= len {
                                    if dir > 0 { 0 } else { len - 1 }
                                } else {
                                    ((find_current as i32 + dir).rem_euclid(len as i32)) as usize
                                };
                                find_current = next;
                                let (bs, be) = matches[next];
                                apply_selection = Some((
                                    char_index_at_byte(&tab.content, bs),
                                    char_index_at_byte(&tab.content, be),
                                    false,
                                ));
                                let before = &tab.content[..bs];
                                let physical_line = before.matches('\n').count();
                                let approximated = (physical_line as f32 * line_height + 26.0 - 80.0).max(0.0);
                                scroll_request = Some(approximated);
                            } else {
                                find_current = 0;
                            }
                        }
                    }
                    if let Some((start, end, focus_editor)) = apply_selection {
                        let mut state = editor_state.unwrap_or_default();
                        state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(start),
                            egui::text::CCursor::new(end),
                        )));
                        state.store(ui.ctx(), editor_id);
                        cursor_value = end;
                        if focus_editor {
                            pending_focus_editor = true;
                        }
                    }
                    let focus_editor_after_show = pending_focus_editor;
                    pending_focus_editor = false;

                    let min_editor_h = (ui.available_height() - 174.0).max(0.0);
                    let mut scroll = ScrollArea::vertical()
                        .id_salt(("editor_scroll", tab.id))
                        .auto_shrink([false, false]);
                    if let Some(offset) = scroll_request {
                        scroll = scroll.vertical_scroll_offset(offset);
                    }
                    let out = scroll.show(ui, |ui| {
                        let text_edit = egui::Frame::new()
                            .inner_margin(Margin {
                                left: 44,
                                right: 44,
                                top: 26,
                                bottom: 26,
                            })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width().max(120.0));
                                let highlight_ranges: &[(usize, usize)] = matches;
                                let mut layouter =
                                    |ui: &Ui, text: &str, wrap_width: f32| -> std::sync::Arc<egui::Galley> {
                                        if highlight_ranges.is_empty() {
                                            theme::layout_text(
                                                ui,
                                                text,
                                                wrap_width,
                                                FontId::proportional(font_size),
                                                ui.visuals().text_color(),
                                                line_height,
                                            )
                                        } else {
                                            theme::layout_text_ranges(
                                                ui,
                                                text,
                                                wrap_width,
                                                FontId::proportional(font_size),
                                                ui.visuals().text_color(),
                                                line_height,
                                                highlight_ranges,
                                                p.match_bg,
                                            )
                                        }
                                    };
                                // The built-in egui caret expands the row rect by 1.5px on
                                // each side. CodeMirror's caret is exactly the line box
                                // height (font-size * 1.78), 2px wide in the accent color.
                                ui.visuals_mut().text_cursor.stroke = egui::Stroke::NONE;
                                let output = TextEdit::multiline(&mut tab.content)
                                    .id(editor_id)
                                    .font(FontId::proportional(font_size))
                                    .desired_width(f32::INFINITY)
                                    .min_size(egui::vec2(0.0, min_editor_h))
                                    .frame(false)
                                    .margin(Margin::ZERO)
                                    .layouter(&mut layouter)
                                    .lock_focus(true)
                                    .show(ui);
                                let menu_outcome =
                                    theme::text_edit_context_menu(&output, &mut tab.content, zh, false);
                                if focus_editor_after_show {
                                    output.response.request_focus();
                                }
                                let has_focus = output.response.has_focus();
                                let now = ui.ctx().input(|i| i.time);
                                let viewport_focused = ui.ctx().input(|i| i.focused);
                                let mut is_empty = false;
                                let mut caret_rect = None;
                                if let Some(range) = output.cursor_range {
                                    cursor_value = range.primary.ccursor.index;
                                    is_empty = range.is_empty();
                                    if has_focus {
                                        let row = output
                                            .galley
                                            .pos_from_cursor(&range.primary)
                                            .translate(output.galley_pos.to_vec2());
                                        // CodeMirror draws the caret over the inline text
                                        // range: baseline - ascent to baseline + descent,
                                        // not the whole 1.78 line box.
                                        let row_local_y = row.min.y - output.galley_pos.y;
                                        let glyph_metrics = output
                                            .galley
                                            .rows
                                            .iter()
                                            .find(|r| {
                                                row_local_y + 0.5 >= r.rect.min.y
                                                    && row_local_y + 0.5 < r.rect.max.y
                                            })
                                            .and_then(|r| r.glyphs.first())
                                            .map(|g| (g.pos.y, g.font_ascent, g.font_height));
                                        let (caret_top, caret_bottom) = caret_span(
                                            row,
                                            output.galley_pos.y,
                                            glyph_metrics,
                                        );
                                        let caret_thin = egui::Rect::from_min_max(
                                            egui::pos2(row.left(), caret_top),
                                            egui::pos2(row.left(), caret_bottom),
                                        );
                                        // egui reports the whole TextEdit as the IME area,
                                        // which makes OS candidate windows appear at the
                                        // bottom of the editor. Point them at the caret row.
                                        let to_global = ui
                                            .ctx()
                                            .layer_transform_to_global(ui.layer_id())
                                            .unwrap_or_default();
                                        let ime_row = ime_area_rect(
                                            row,
                                            ui.clip_rect().right(),
                                            cfg!(target_os = "windows"),
                                        );
                                        let ime_rect = to_global * ime_row;
                                        let cursor_rect = to_global * caret_thin;
                                        ui.ctx().output_mut(|o| {
                                            o.ime = Some(egui::output::IMEOutput {
                                                rect: ime_rect,
                                                cursor_rect,
                                            });
                                        });
                                        if is_empty {
                                            caret_rect =
                                                Some((row.left(), caret_top, caret_bottom));
                                        }
                                    }
                                }
                                let cursor_moved = cursor_value != old_cursor_index;
                                let key_or_text = ui.input(|i| {
                                    i.events.iter().any(|event| {
                                        matches!(
                                            event,
                                            egui::Event::Key { .. } | egui::Event::Text(_)
                                        )
                                    })
                                });
                                if (has_focus
                                    && (output.response.changed()
                                        || output.response.clicked()
                                        || output.response.dragged()
                                        || cursor_moved
                                        || key_or_text))
                                    || menu_outcome.changed
                                    || menu_outcome.cursor.is_some()
                                {
                                    caret_activity = now;
                                }
                                if let Some((x, top, bottom)) = caret_rect {
                                    let phase = (now - caret_activity).max(0.0) % 1.2;
                                    if viewport_focused && is_empty && phase < 0.6 {
                                        let rect = egui::Rect::from_min_max(
                                            egui::pos2(x - 1.0, top),
                                            egui::pos2(x + 1.0, bottom),
                                        );
                                        ui.painter().rect_filled(
                                            rect,
                                            egui::CornerRadius::ZERO,
                                            p.accent,
                                        );
                                    }
                                    if viewport_focused && is_empty {
                                        let wake = if phase < 0.6 {
                                            0.6 - phase
                                        } else {
                                            1.2 - phase
                                        };
                                        ui.ctx().request_repaint_after(Duration::from_secs_f64(
                                            wake.max(0.01),
                                        ));
                                    }
                                }
                                // TS editor content padding-bottom: 140px (26 + 114).
                                ui.add_space(114.0);
                                (output, menu_outcome)
                            })
                            .inner;
                        edit_response = Some(text_edit.0.response.changed() || text_edit.1.changed);
                        if let Some(cursor) = text_edit.1.cursor {
                            cursor_value = cursor;
                        } else if let Some(range) = text_edit.0.cursor_range {
                            cursor_value = range.primary.ccursor.index;
                        }
                        for &(start, end) in &blocks_meta {
                            let top = text_edit.0.galley_pos.y
                                + text_edit
                                    .0
                                    .galley
                                    .pos_from_ccursor(egui::text::CCursor::new(start))
                                    .min
                                    .y;
                            let bottom = text_edit.0.galley_pos.y
                                + text_edit
                                    .0
                                    .galley
                                    .pos_from_ccursor(egui::text::CCursor::new(end))
                                    .max
                                    .y;
                            screen_values.push((top, bottom));
                        }
                    });
                    scroll_offset_value = out.state.offset.y;
                    scroll_max_value = (out.content_size.y - out.inner_rect.height()).max(0.0);
                    inner_top_value = out.inner_rect.top();
                });
            edit_changed = edit_response.unwrap_or(false);
            editor_offset = scroll_offset_value;
            editor_max = scroll_max_value;
            inner_top = inner_top_value;
            cursor_index = cursor_value;
            raw_screen = screen_values;
            tab.scroll_offset = editor_offset;
            tab.cursor = cursor_index;
            if edit_changed {
                tab.rev = tab.rev.wrapping_add(1);
                tab.dirty = true;
                let panel_visible = self.panel_visible;
                if panel_visible && !find_open {
                    self.retranslate_at = Some(Instant::now() + Duration::from_millis(1200));
                }
                if find_open {
                    ctx.request_repaint();
                }
                self.mark_session_changed();
            }
        }

        self.find_open = find_open;
        self.find_query = find_query;
        self.find_current = find_current;
        self.find_cache_tab = find_cache_tab;
        self.find_cache_rev = find_cache_rev;
        self.find_cache_query = find_cache_query;
        self.find_cache_matches = find_cache_matches;
        self.frame_editor_offset = editor_offset;
        self.editor_max = editor_max;
        self.cursor_index = cursor_index;
        self.caret_activity = caret_activity;
        self.editor_inner_top = inner_top;
        self.sync.editor_blocks = raw_screen
            .iter()
            .map(|(top, bottom)| {
                (
                    top - self.editor_inner_top + editor_offset,
                    bottom - self.editor_inner_top + editor_offset,
                )
            })
            .collect();
    }

    pub fn status_bar(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.active_tab() else { return };
        let p = theme::palette_ctx(ctx);
        let char_count = tab.content.encode_utf16().count();
        let total_chars = tab.content.chars().count();
        let cursor = self.cursor_index.min(total_chars);
        let before = &tab.content;
        let mut line = 1usize;
        let mut col = 1usize;
        for ch in before.chars().take(cursor) {
            if ch == '\n' {
                line += 1;
                col = 1;
            } else {
                col += ch.len_utf16();
            }
        }
        let saved_text = if tab.dirty {
            self.t("未保存", "Unsaved")
        } else {
            self.t("已保存", "Saved")
        };
        let state_color = if tab.dirty { p.accent } else { p.muted };
        let zh = self.lang == Lang::Zh;
        let line_label = if zh {
            format!("行 {line}, 列 {col}")
        } else {
            format!("Ln {line}, Col {col}")
        };
        let count_label = if zh {
            format!("{char_count} 字")
        } else {
            format!("{char_count} chars")
        };
        egui::TopBottomPanel::bottom("statusbar")
            .exact_height(26.0)
            .frame(
                egui::Frame::new()
                    .fill(Color32::TRANSPARENT)
                    .inner_margin(Margin {
                        left: 12,
                        right: 12,
                        top: 0,
                        bottom: 0,
                    }),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                ui.painter().hline(
                    rect.x_range(),
                    rect.top() + 0.5,
                    Stroke::new(1.0, p.border),
                );
                ui.horizontal_centered(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(18.0, 0.0);
                    ui.label(RichText::new(line_label).size(11.5).color(p.muted));
                    ui.label(RichText::new(count_label).size(11.5).color(p.muted));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new(saved_text).size(11.5).color(state_color));
                    });
                });
            });
    }

    pub fn toast_overlay(&mut self, ctx: &egui::Context) {
        let Some((message, _)) = &self.toast else { return };
        let p = theme::palette_ctx(ctx);
        let max_w = (ctx.screen_rect().width() * 0.7).max(160.0);
        egui::Area::new(egui::Id::new("toast"))
            .anchor(Align2::CENTER_BOTTOM, [0.0, -46.0])
            .order(egui::Order::Foreground)
            .interactable(false)
            .show(ctx, |ui| {
                ui.set_max_width(max_w);
                egui::Frame::new()
                    .fill(p.toast_bg)
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(message).size(12.5).color(Color32::WHITE),
                            )
                            .wrap(),
                        );
                    });
            });
    }

    pub fn handle_window_resize(&self, ctx: &egui::Context) {
        if self.window_state.maximized {
            return;
        }
        let edge = 5.0;
        let rect = ctx.screen_rect();
        let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
            return;
        };
        if !rect.contains(pos) {
            return;
        }
        let left = pos.x - rect.left() <= edge;
        let right = rect.right() - pos.x <= edge;
        let top = pos.y - rect.top() <= edge;
        let bottom = rect.bottom() - pos.y <= edge;
        let (direction, cursor) = match (left, right, top, bottom) {
            (true, _, true, _) => (
                egui::ResizeDirection::NorthWest,
                egui::CursorIcon::ResizeNwSe,
            ),
            (_, true, true, _) => (
                egui::ResizeDirection::NorthEast,
                egui::CursorIcon::ResizeNeSw,
            ),
            (true, _, _, true) => (
                egui::ResizeDirection::SouthWest,
                egui::CursorIcon::ResizeNeSw,
            ),
            (_, true, _, true) => (
                egui::ResizeDirection::SouthEast,
                egui::CursorIcon::ResizeNwSe,
            ),
            (true, _, _, _) => (egui::ResizeDirection::West, egui::CursorIcon::ResizeHorizontal),
            (_, true, _, _) => (egui::ResizeDirection::East, egui::CursorIcon::ResizeHorizontal),
            (_, _, true, _) => (egui::ResizeDirection::North, egui::CursorIcon::ResizeVertical),
            (_, _, _, true) => (egui::ResizeDirection::South, egui::CursorIcon::ResizeVertical),
            _ => return,
        };
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
        }
    }

    pub fn window_background(&self, ctx: &egui::Context) {
        let p = theme::palette_ctx(ctx);
        let radius = if self.window_state.maximized {
            0
        } else {
            theme::WINDOW_CORNER_RADIUS
        };
        let painter = ctx.layer_painter(egui::LayerId::background());
        painter.rect_filled(
            ctx.screen_rect(),
            CornerRadius::same(radius),
            p.bg,
        );
    }

    pub fn window_border(&self, ctx: &egui::Context) {
        let p = theme::palette_ctx(ctx);
        let radius = if self.window_state.maximized {
            0
        } else {
            theme::WINDOW_CORNER_RADIUS
        };
        let rect = ctx.screen_rect().shrink(0.5);
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("window_border"),
        ));
        painter.rect_stroke(
            rect,
            CornerRadius::same(radius),
            Stroke::new(1.0, p.border),
            egui::StrokeKind::Inside,
        );
    }

    pub fn handle_close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.allow_close {
            self.save_session_now();
            self.session_save_at = None;
            return;
        }
        // Keep the window alive until every dirty tab has been handled.
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        if self.closing {
            return;
        }
        self.closing = true;
        self.cancel_translation();
        self.close_queue = self
            .tabs
            .iter()
            .filter(|tab| tab.dirty)
            .map(|tab| tab.id)
            .collect();
        self.advance_quit(ctx);
    }
}
