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

fn paint_dotted_underline(ui: &Ui, rect: Rect, color: Color32) {
    let y = (rect.bottom() - 2.0).max(rect.top());
    let mut x = rect.left();
    let painter = ui.painter();
    while x < rect.right() {
        painter.circle_filled(egui::pos2(x, y), 0.65, color);
        x += 3.5;
    }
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
                    if current != self.last_translated_content {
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
        let events = ctx.input(|i| i.events.clone());
        for event in events {
            let egui::Event::Key { key, pressed: true, modifiers, .. } = event else { continue };
            if !modifiers.command || modifiers.alt {
                continue;
            }
            let shift = modifiers.shift;
            match (key, shift) {
                (egui::Key::N, false) => self.new_tab(),
                (egui::Key::O, false) => {
                    self.file_dialog = Some(FileDialogState {
                        kind: DialogKind::Open,
                        path: self
                            .active_tab()
                            .and_then(|t| t.path.as_ref())
                            .map(|p| p.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default())
                            .unwrap_or_else(|| storage::data_dir().to_string_lossy().to_string()),
                        error: String::new(),
                    });
                }
                (egui::Key::S, false) => {
                    let index = self.active;
                    if !self.save_tab(index, false) {
                        // Save-as dialog is opened inside save_tab when needed.
                    }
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
                (egui::Key::T, true) => self.toggle_panel(),
                (egui::Key::R, true) => {
                    if self.panel_visible {
                        self.start_translation();
                    }
                }
                (egui::Key::A, true) => self.open_audit(),
                (egui::Key::Comma, _) => self.open_settings(),
                (egui::Key::Equals | egui::Key::Plus, false) => self.zoom(1.0),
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
                if let Err(err) = self.open_path(&path, true) {
                    self.toast_error(err);
                }
            }
        }
    }

    pub fn toast_error(&mut self, err: String) {
        let message = match err.as_str() {
            "TOO_LARGE" => self.t("文件超过 5 MB，暂不支持打开", "File is larger than 5 MB").to_string(),
            "BINARY" => self.t("这看起来不是文本文件", "This does not look like a text file").to_string(),
            _ => self.t("无法打开这个文件", "Could not open this file").to_string(),
        };
        self.show_toast(message);
    }

    pub fn top_bar(&mut self, ctx: &egui::Context) {
        let p = theme::palette_ctx(ctx);
        let zh = self.lang == Lang::Zh;
        let mut action_new = false;
        let mut action_open = false;
        let mut action_save = false;
        let mut action_save_as = false;
        let mut action_close_tab = false;
        let mut action_retranslate = false;
        let mut action_zoom: Option<f32> = None;
        let mut action_zoom_reset = false;
        let mut clicked_tab: Option<u64> = None;
        let mut close_tab: Option<u64> = None;
        let mut toggle_translate = false;
        let mut open_settings = false;
        let mut open_audit = false;
        let mut menu_clicked = false;
        let mut menu_rect = Rect::NOTHING;
        let active = self.active;

        let new_tooltip = self.t("新建 (Ctrl+N)", "New (Ctrl+N)");
        let translate_tooltip = self.t("翻译 (Ctrl+Shift+T)", "Translate (Ctrl+Shift+T)");
        let menu_tooltip = self.t("菜单", "Menu");

        egui::TopBottomPanel::top("topbar")
            .exact_height(38.0)
            .frame(
                egui::Frame::new()
                    .fill(p.tabbar_bg)
                    .inner_margin(Margin::ZERO),
            )
            .show_separator_line(false)
            .show(ctx, |ui| {
                let bar = ui.max_rect();
                ui.painter()
                    .hline(bar.x_range(), bar.bottom() - 0.5, Stroke::new(1.0, p.border));

                let right = bar.right() - 6.0;
                let menu_w = 28.0;
                let menu_btn_rect = Rect::from_min_size(
                    egui::pos2(right - menu_w, bar.top() + 6.0),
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
                                        if close_resp.clicked() {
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
                    action_new = true;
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
            });

        if menu_clicked {
            self.menu_open = !self.menu_open;
        }

        if self.menu_open {
            let menu_w = 232.0;
            let screen = ctx.screen_rect();
            let mut pos = egui::pos2(menu_rect.right() - menu_w, menu_rect.bottom() + 4.0);
            pos.x = pos
                .x
                .clamp(screen.left() + 6.0, (screen.right() - menu_w - 6.0).max(screen.left() + 6.0));
            pos.y = pos.y.min((screen.bottom() - 320.0).max(screen.top() + 6.0));
            let item_w = menu_w - 12.0;
            let mut close_menu = false;
            let area = egui::Area::new(egui::Id::new("app_menu"))
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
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
                            let new_lbl = if zh { "新建" } else { "New" };
                            let open_lbl = if zh { "打开…" } else { "Open…" };
                            let save_lbl = if zh { "保存" } else { "Save" };
                            let save_as_lbl = if zh { "另存为…" } else { "Save As…" };
                            let close_lbl = if zh { "关闭标签" } else { "Close Tab" };
                            let retrans_lbl = if zh { "重新翻译" } else { "Re-translate" };
                            let audit_lbl = if zh { "AI 审计" } else { "AI Audit" };
                            let settings_lbl = if zh { "设置" } else { "Settings" };
                            let zoom_in_lbl = if zh { "放大" } else { "Zoom In" };
                            let zoom_out_lbl = if zh { "缩小" } else { "Zoom Out" };
                            let zoom_reset_lbl = if zh { "重置缩放" } else { "Reset Zoom" };

                            if theme::menu_item(ui, "menu_new", new_lbl, "Ctrl+N", item_w)
                                .clicked()
                            {
                                action_new = true;
                                close_menu = true;
                            }
                            if theme::menu_item(ui, "menu_open", open_lbl, "Ctrl+O", item_w)
                                .clicked()
                            {
                                action_open = true;
                                close_menu = true;
                            }
                            if theme::menu_item(ui, "menu_save", save_lbl, "Ctrl+S", item_w)
                                .clicked()
                            {
                                action_save = true;
                                close_menu = true;
                            }
                            if theme::menu_item(
                                ui,
                                "menu_save_as",
                                save_as_lbl,
                                "Ctrl+Shift+S",
                                item_w,
                            )
                            .clicked()
                            {
                                action_save_as = true;
                                close_menu = true;
                            }
                            if theme::menu_item(
                                ui,
                                "menu_close_tab",
                                close_lbl,
                                "Ctrl+W",
                                item_w,
                            )
                            .clicked()
                            {
                                action_close_tab = true;
                                close_menu = true;
                            }
                            ui.add_space(4.0);
                            let rect = ui.available_rect_before_wrap();
                            ui.painter().hline(
                                rect.x_range(),
                                rect.top(),
                                Stroke::new(1.0, p.border),
                            );
                            ui.add_space(4.0);
                            if theme::menu_item(
                                ui,
                                "menu_retranslate",
                                retrans_lbl,
                                "Ctrl+Shift+R",
                                item_w,
                            )
                            .clicked()
                            {
                                action_retranslate = true;
                                close_menu = true;
                            }
                            if theme::menu_item(
                                ui,
                                "menu_audit",
                                audit_lbl,
                                "Ctrl+Shift+A",
                                item_w,
                            )
                            .clicked()
                            {
                                open_audit = true;
                                close_menu = true;
                            }
                            if theme::menu_item(
                                ui,
                                "menu_settings",
                                settings_lbl,
                                "Ctrl+,",
                                item_w,
                            )
                            .clicked()
                            {
                                open_settings = true;
                                close_menu = true;
                            }
                            ui.add_space(4.0);
                            let rect = ui.available_rect_before_wrap();
                            ui.painter().hline(
                                rect.x_range(),
                                rect.top(),
                                Stroke::new(1.0, p.border),
                            );
                            ui.add_space(4.0);
                            if theme::menu_item(ui, "menu_zoom_in", zoom_in_lbl, "Ctrl+=", item_w)
                                .clicked()
                            {
                                action_zoom = Some(1.0);
                                close_menu = true;
                            }
                            if theme::menu_item(
                                ui,
                                "menu_zoom_out",
                                zoom_out_lbl,
                                "Ctrl+-",
                                item_w,
                            )
                            .clicked()
                            {
                                action_zoom = Some(-1.0);
                                close_menu = true;
                            }
                            if theme::menu_item(
                                ui,
                                "menu_zoom_reset",
                                zoom_reset_lbl,
                                "Ctrl+0",
                                item_w,
                            )
                            .clicked()
                            {
                                action_zoom_reset = true;
                                close_menu = true;
                            }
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

        if action_new {
            self.new_tab();
        }
        if action_open {
            self.file_dialog = Some(FileDialogState {
                kind: DialogKind::Open,
                path: self
                    .active_tab()
                    .and_then(|t| t.path.as_ref())
                    .map(|p| p.parent().map(|d| d.to_string_lossy().to_string()).unwrap_or_default())
                    .unwrap_or_else(|| ".".into()),
                error: String::new(),
            });
        }
        if action_save {
            let index = self.active;
            self.save_tab(index, false);
        }
        if action_save_as {
            let index = self.active;
            self.save_tab(index, true);
        }
        if action_close_tab {
            if let Some(id) = self.active_tab().map(|tab| tab.id) {
                self.close_tab_request(id);
            }
        }
        if action_retranslate && self.panel_visible {
            self.start_translation();
        }
        if let Some(delta) = action_zoom {
            self.zoom(delta);
        }
        if action_zoom_reset {
            self.zoom_reset();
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
        if open_settings {
            self.open_settings();
        }
        if open_audit {
            self.open_audit();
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
                    .fill(p.bg)
                    .inner_margin(Margin::ZERO),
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
                                for (index, block) in blocks.iter().enumerate() {
                                    let color = match block.state {
                                        BlockUiState::Pending | BlockUiState::Streaming => p.muted,
                                        BlockUiState::Done | BlockUiState::Error => p.fg,
                                    };
                                    let label = egui::Label::new(
                                        RichText::new(block.display_text())
                                            .font(FontId::proportional(font_size))
                                            .color(color)
                                            .line_height(Some(line_height)),
                                    )
                                    .wrap()
                                    .sense(Sense::click());
                                    let response = ui.add(label);
                                    if matches!(block.state, BlockUiState::Error) {
                                        paint_dotted_underline(ui, response.rect, p.muted);
                                    }
                                    if response.clicked() {
                                        clicked_block = Some(index);
                                    }
                                    raw_blocks.push((response.rect.top(), response.rect.bottom()));
                                    if index + 1 < blocks.len() {
                                        ui.add_space(line_height);
                                    }
                                }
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
            if let Some(top) = self.sync.editor_blocks.get(index).map(|pair| pair.0) {
                self.sync.pending_editor = Some(top.max(0.0));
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
        let old_cursor_index = self.cursor_index;
        let mut caret_activity = self.caret_activity;
        let blocks_meta: Vec<(usize, usize)> = self
            .panel_blocks
            .iter()
            .map(|block| (block.char_start, block.char_end))
            .collect();
        let raw_screen: Vec<(f32, f32)>;
        let edit_changed: bool;
        let cursor_index: usize;
        let editor_offset: f32;
        let editor_max: f32;
        let inner_top: f32;

        {
            let Some(tab) = self.tabs.get_mut(active) else { return };
            let mut edit_response = None;
            let mut scroll_offset_value = 0.0f32;
            let mut scroll_max_value = 0.0f32;
            let mut inner_top_value = 0.0f32;
            let mut cursor_value = 0usize;
            let mut screen_values: Vec<(f32, f32)> = Vec::new();
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::new()
                        .fill(p.bg)
                        .inner_margin(Margin::ZERO),
                )
                .show(ctx, |ui| {
                    let mut scroll = ScrollArea::vertical()
                        .id_salt(("editor_scroll", tab.id))
                        .auto_shrink([false, false]);
                    if let Some(offset) = pending_editor {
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
                                let mut layouter =
                                    |ui: &Ui, text: &str, wrap_width: f32| -> std::sync::Arc<egui::Galley> {
                                        theme::layout_text(
                                            ui,
                                            text,
                                            wrap_width,
                                            FontId::proportional(font_size),
                                            ui.visuals().text_color(),
                                            font_size * 1.78,
                                        )
                                    };
                                // The built-in egui caret expands the row rect by 1.5px on
                                // each side. CodeMirror's caret is exactly the line box
                                // height (font-size * 1.78), 2px wide in the accent color.
                                ui.visuals_mut().text_cursor.stroke = egui::Stroke::NONE;
                                let output = TextEdit::multiline(&mut tab.content)
                                    .font(FontId::proportional(font_size))
                                    .desired_width(f32::INFINITY)
                                    .frame(false)
                                    .margin(Margin::ZERO)
                                    .layouter(&mut layouter)
                                    .lock_focus(true)
                                    .show(ui);
                                let has_focus = output.response.has_focus();
                                let now = ui.ctx().input(|i| i.time);
                                let viewport_focused = ui.ctx().input(|i| i.focused);
                                let mut is_empty = false;
                                let mut caret_rect = None;
                                if let Some(range) = output.cursor_range {
                                    cursor_value = range.primary.ccursor.index;
                                    is_empty = range.is_empty();
                                    if has_focus && is_empty {
                                        let row = output
                                            .galley
                                            .pos_from_cursor(&range.primary)
                                            .translate(output.galley_pos.to_vec2());
                                        caret_rect = Some((row.left(), row.top(), row.bottom()));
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
                                if has_focus
                                    && (output.response.changed()
                                        || output.response.clicked()
                                        || output.response.dragged()
                                        || cursor_moved
                                        || key_or_text)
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
                                output
                            })
                            .inner;
                        edit_response = Some(text_edit.response.changed());
                        if let Some(range) = text_edit.cursor_range {
                            cursor_value = range.primary.ccursor.index;
                        }
                        for &(start, end) in &blocks_meta {
                            let top = text_edit.galley_pos.y
                                + text_edit
                                    .galley
                                    .pos_from_ccursor(egui::text::CCursor::new(start))
                                    .min
                                    .y;
                            let bottom = text_edit.galley_pos.y
                                + text_edit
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
            if edit_changed {
                tab.dirty = true;
                let panel_visible = self.panel_visible;
                if panel_visible {
                    self.retranslate_at = Some(Instant::now() + Duration::from_millis(1200));
                }
                self.mark_session_changed();
            }
        }

        self.frame_editor_offset = editor_offset;
        self.editor_max = editor_max;
        self.cursor_index = cursor_index;
        self.caret_activity = caret_activity;
        self.editor_blocks_screen = raw_screen;
        self.editor_inner_top = inner_top;
        self.sync.editor_blocks = self
            .editor_blocks_screen
            .iter()
            .map(|(top, bottom)| {
                (
                    top - self.editor_inner_top + editor_offset,
                    bottom - self.editor_inner_top + editor_offset,
                )
            })
            .collect();
        ctx.request_repaint_after(Duration::from_millis(250));
    }

    pub fn status_bar(&mut self, ctx: &egui::Context) {
        let Some(tab) = self.active_tab() else { return };
        let p = theme::palette_ctx(ctx);
        let char_count = tab.content.chars().count();
        let cursor = self.cursor_index.min(char_count);
        let before = &tab.content;
        let mut line = 1usize;
        let mut col = 1usize;
        for (count, ch) in before.chars().take(cursor).enumerate() {
            let _ = count;
            if ch == '\n' {
                line += 1;
                col = 1;
            } else {
                col += 1;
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
            format!("Line {line}, Col {col}")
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
                    .fill(p.bg)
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

    pub fn handle_close_request(&mut self, ctx: &egui::Context) {
        if !ctx.input(|i| i.viewport().close_requested()) {
            return;
        }
        if self.closing {
            self.save_session_now();
            return;
        }
        let dirty = self
            .tabs
            .iter()
            .find(|tab| tab.dirty)
            .map(|tab| (tab.id, tab.name.clone()));
        if let Some((id, name)) = dirty {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.confirm = Some(ConfirmState {
                tab_id: Some(id),
                name,
                action: PendingClose::Quit,
            });
        } else {
            self.closing = true;
            self.save_session_now();
        }
    }
}
