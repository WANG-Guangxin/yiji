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
        let mut action_new = false;
        let mut action_open = false;
        let mut action_save = false;
        let mut clicked_tab: Option<u64> = None;
        let mut close_tab: Option<u64> = None;
        let mut toggle_translate = false;
        let mut open_settings = false;
        let mut open_audit = false;
        let active = self.active;

        egui::TopBottomPanel::top("topbar").show(ctx, |ui| {
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                let plus = ui.button("＋");
                if plus.on_hover_text(self.t("新建 (Ctrl+N)", "New (Ctrl+N)")).clicked() {
                    action_new = true;
                }
                if ui
                    .button(self.t("打开", "Open"))
                    .on_hover_text("Ctrl+O")
                    .clicked()
                {
                    action_open = true;
                }
                if ui
                    .button(self.t("保存", "Save"))
                    .on_hover_text("Ctrl+S")
                    .clicked()
                {
                    action_save = true;
                }
                ui.separator();
                ScrollArea::horizontal()
                    .id_salt("tabs_scroll")
                    .max_height(24.0)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            for (index, tab) in self.tabs.iter().enumerate() {
                                let label = format!(
                                    "{}{}",
                                    tab.name,
                                    if tab.dirty { " ●" } else { "" }
                                );
                                if ui.selectable_label(index == active, label).clicked() {
                                    clicked_tab = Some(tab.id);
                                }
                                if ui
                                    .small_button("×")
                                    .on_hover_text(self.t("关闭标签", "Close tab"))
                                    .clicked()
                                {
                                    close_tab = Some(tab.id);
                                }
                                ui.add_space(2.0);
                            }
                        });
                    });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let translate_label = self.t("译", "Translate");
                    let button = ui.selectable_label(self.panel_visible, translate_label);
                    if button
                        .on_hover_text("Ctrl+Shift+T")
                        .clicked()
                    {
                        toggle_translate = true;
                    }
                    if ui.button(self.t("审计", "Audit")).on_hover_text("Ctrl+Shift+A").clicked() {
                        open_audit = true;
                    }
                    if ui.button(self.t("设置", "Settings")).on_hover_text("Ctrl+,").clicked() {
                        open_settings = true;
                    }
                });
            });
            ui.add_space(2.0);
        });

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
        let mut do_retranslate = false;
        let mut do_cancel = false;
        let mut clicked_block: Option<usize> = None;
        let mut raw_blocks: Vec<(f32, f32)> = Vec::new();
        let mut panel_offset = 0.0f32;
        let mut panel_max = 0.0f32;
        let font_size = self.font_size;
        let done_count = self
            .panel_blocks
            .iter()
            .filter(|b| matches!(b.state, BlockUiState::Done | BlockUiState::Error))
            .count();
        let total = self.panel_blocks.len();
        let zh = self.lang == Lang::Zh;
        let panel_message = self.panel_message.clone();
        let has_translation = self.translation.is_some();

        egui::SidePanel::right("translation_side")
            .resizable(true)
            .default_width(420.0)
            .width_range(280.0..=820.0)
            .show(ctx, |ui| {
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(if zh { "译文" } else { "Translation" }).strong());
                    if total > 0 {
                        ui.label(
                            RichText::new(format!("{done_count}/{total}"))
                                .size(11.0)
                                .weak(),
                        );
                    }
                    if has_translation && ui.small_button(if zh { "取消" } else { "Cancel" }).clicked() {
                        do_cancel = true;
                    }
                    if ui
                        .small_button(if zh { "重新翻译" } else { "Re-translate" })
                        .clicked()
                    {
                        do_retranslate = true;
                    }
                });
                ui.separator();
                let mut scroll = ScrollArea::vertical()
                    .id_salt("translation_scroll")
                    .auto_shrink([false, false]);
                if let Some(offset) = pending_panel {
                    scroll = scroll.vertical_scroll_offset(offset);
                }
                let blocks = &self.panel_blocks;
                let out = scroll.show(ui, |ui| {
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(44, 26))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width().max(120.0));
                            let text_color = ui.visuals().text_color();
                            let weak = ui.visuals().weak_text_color();
                            let error_color = Color32::from_rgb(210, 135, 60);
                            if blocks.is_empty() {
                                let msg = if panel_message.is_empty() {
                                    if zh { "这里没有可翻译的内容。" } else { "Nothing to translate here." }
                                } else {
                                    panel_message.as_str()
                                };
                                ui.label(RichText::new(msg).color(weak));
                            } else {
                                for (index, block) in blocks.iter().enumerate() {
                                    let color = match block.state {
                                        BlockUiState::Pending | BlockUiState::Streaming => weak,
                                        BlockUiState::Done => text_color,
                                        BlockUiState::Error => error_color,
                                    };
                                    let label = egui::Label::new(
                                        RichText::new(block.display_text())
                                            .font(FontId::proportional(font_size))
                                            .color(color),
                                    )
                                    .wrap()
                                    .sense(egui::Sense::click());
                                    let response = ui.add(label);
                                    if response.clicked() {
                                        clicked_block = Some(index);
                                    }
                                    raw_blocks.push((response.rect.top(), response.rect.bottom()));
                                    if index + 1 < blocks.len() {
                                        ui.add_space(font_size * 0.9);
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

        if do_cancel {
            self.cancel_translation();
        }
        if do_retranslate {
            self.start_translation();
        }
        if let Some(index) = clicked_block {
            if let Some(top) = self.sync.editor_blocks.get(index).map(|pair| pair.0) {
                self.sync.pending_editor = Some(top.max(0.0));
                ctx.request_repaint();
            }
        }
    }

    pub fn central_editor(&mut self, ctx: &egui::Context, pending_editor: Option<f32>) {
        let Some(active) = self.tabs.get(self.active).map(|_| self.active) else {
            return;
        };
        let font_size = self.font_size;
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
            egui::CentralPanel::default().show(ctx, |ui| {
                let mut scroll = ScrollArea::vertical()
                    .id_salt(("editor_scroll", tab.id))
                    .auto_shrink([false, false]);
                if let Some(offset) = pending_editor {
                    scroll = scroll.vertical_scroll_offset(offset);
                }
                let out = scroll.show(ui, |ui| {
                    let text_edit = egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(44, 26))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width().max(120.0));
                            TextEdit::multiline(&mut tab.content)
                                .font(FontId::proportional(font_size))
                                .desired_width(f32::INFINITY)
                                .frame(false)
                                .lock_focus(true)
                                .show(ui)
                        })
                        .inner;
                    edit_response = Some(text_edit.response.changed());
                    if let Some(range) = text_edit.cursor_range {
                        cursor_value = range.primary.ccursor.index;
                    }
                    for &(start, end) in &blocks_meta {
                        let top = text_edit.galley_pos.y
                            + text_edit.galley.pos_from_ccursor(egui::text::CCursor::new(start)).min.y;
                        let bottom = text_edit.galley_pos.y
                            + text_edit.galley.pos_from_ccursor(egui::text::CCursor::new(end)).max.y;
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
        let state_color = if tab.dirty {
            Color32::from_rgb(47, 111, 235)
        } else {
            ctx.style().visuals.weak_text_color()
        };
        let line_label = format!("{} {line}, {} {col}", self.t("行", "Line"), self.t("列", "Col"));
        let count_label = format!("{char_count} {}", self.t("字", "chars"));
        egui::TopBottomPanel::bottom("statusbar").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(line_label).size(11.0).weak());
                ui.label(RichText::new(count_label).size(11.0).weak());
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(saved_text).size(11.0).color(state_color));
                });
            });
        });
    }

    pub fn toast_overlay(&mut self, ctx: &egui::Context) {
        let Some((message, _)) = &self.toast else { return };
        egui::Area::new(egui::Id::new("toast"))
            .anchor(egui::Align2::CENTER_BOTTOM, [0.0, -48.0])
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.label(RichText::new(message).color(Color32::WHITE));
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
