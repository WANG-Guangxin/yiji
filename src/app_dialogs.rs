impl App {
    pub fn open_audit(&mut self) {
        if let Ok(mut log) = self.audit.lock() {
            log.reload();
            self.audit_entries = log.entries.clone();
        }
        self.audit_selected = self.audit_entries.len().checked_sub(1);
        self.audit_open = true;
    }

    fn style_label(zh: bool, id: &str) -> &'static str {
        match id {
            "technical" => if zh { "技术文档" } else { "Technical" },
            "readme" => "README",
            "academic" => if zh { "学术" } else { "Academic" },
            "literal" => if zh { "直译" } else { "Literal" },
            "casual" => if zh { "口语" } else { "Casual" },
            _ => "Custom",
        }
    }

    fn audit_entry_tokens(entry: &AuditEntry) -> String {
        match entry.total_tokens {
            Some(total) => format!(
                "{}{} tokens",
                if entry.tokens_estimated { "~" } else { "" },
                storage::format_token_count(total)
            ),
            None => "— tokens".to_string(),
        }
    }

    pub fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.settings_open = false;
            return;
        }
        let mut open = true;
        let mut save = false;
        let mut cancel = false;
        let zh = self.lang == Lang::Zh;
        egui::Window::new(if zh { "设置" } else { "Settings" })
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .show(ctx, |ui| {
                ScrollArea::vertical().max_height(430.0).id_salt("settings_scroll").show(ui, |ui| {
                    ui.label(if zh { "接口地址" } else { "Base URL" });
                    ui.add(TextEdit::singleline(&mut self.settings_draft.base_url).desired_width(f32::INFINITY));
                    ui.label(if zh { "模型" } else { "Model" });
                    ui.add(TextEdit::singleline(&mut self.settings_draft.model).desired_width(f32::INFINITY));
                    ui.label("API Key");
                    let key_hint = if self.api_key.trim().is_empty() {
                        "sk-…".to_string()
                    } else if zh {
                        "已保存，留空则不修改".to_string()
                    } else {
                        "Saved; leave empty to keep".to_string()
                    };
                    ui.add(
                        TextEdit::singleline(&mut self.key_draft)
                            .password(true)
                            .hint_text(key_hint)
                            .desired_width(f32::INFINITY),
                    );
                    ui.horizontal(|ui| {
                        ui.label(if zh { "目标语言" } else { "Target language" });
                        egui::ComboBox::from_id_salt("set_target_lang")
                            .selected_text(&self.settings_draft.target_lang)
                            .show_ui(ui, |ui| {
                                for lang in TARGET_LANGS {
                                    ui.selectable_value(
                                        &mut self.settings_draft.target_lang,
                                        (*lang).to_string(),
                                        *lang,
                                    );
                                }
                            });
                        ui.label(if zh { "翻译风格" } else { "Style" });
                        egui::ComboBox::from_id_salt("set_style")
                            .selected_text(Self::style_label(zh, &self.settings_draft.style_preset))
                            .show_ui(ui, |ui| {
                                for style in STYLE_IDS {
                                    ui.selectable_value(
                                        &mut self.settings_draft.style_preset,
                                        (*style).to_string(),
                                        Self::style_label(zh, style),
                                    );
                                }
                            });
                    });
                    ui.label(if zh { "额外要求（可空）" } else { "Extra instructions (optional)" });
                    ui.add(TextEdit::singleline(&mut self.settings_draft.extra_instructions).desired_width(f32::INFINITY));
                    ui.horizontal(|ui| {
                        ui.label(if zh { "系统提示词" } else { "System prompt" });
                        if ui.button(if zh { "恢复默认" } else { "Restore default" }).clicked() {
                            self.settings_draft.system_prompt = DEFAULT_SYSTEM_PROMPT.to_string();
                        }
                    });
                    let prompt = if self.settings_draft.system_prompt.trim().is_empty() {
                        DEFAULT_SYSTEM_PROMPT.to_string()
                    } else {
                        self.settings_draft.system_prompt.clone()
                    };
                    let mut prompt_buf = prompt;
                    if ui
                        .add(TextEdit::multiline(&mut prompt_buf).desired_rows(8).desired_width(f32::INFINITY))
                        .changed()
                    {
                        self.settings_draft.system_prompt = prompt_buf;
                    }
                    ui.small(if zh {
                        "可用变量：{{sourceLang}} {{targetLang}} {{style}} {{extra}} {{glossary}}"
                    } else {
                        "Variables: {{sourceLang}} {{targetLang}} {{style}} {{extra}} {{glossary}}"
                    });
                    ui.label(if zh {
                        "术语表（每行：源 => 目标）"
                    } else {
                        "Glossary (one per line: source => target)"
                    });
                    ui.add(
                        TextEdit::multiline(&mut self.settings_glossary)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                });
                ui.add_space(8.0);
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(if zh { "保存" } else { "Save" }).clicked() {
                        save = true;
                    }
                    if ui.button(if zh { "取消" } else { "Cancel" }).clicked() {
                        cancel = true;
                    }
                });
            });

        if save {
            let mut glossary: Vec<GlossaryEntry> = Vec::new();
            for line in self.settings_glossary.lines() {
                if let Some((from, to)) = line.split_once("=>") {
                    let from = from.trim();
                    let to = to.trim();
                    if !from.is_empty() && !to.is_empty() {
                        glossary.push(GlossaryEntry { from: from.into(), to: to.into() });
                    }
                }
            }
            self.settings_draft.glossary = glossary;
            self.settings_draft.extra_instructions = self.settings_draft.extra_instructions.trim().to_string();
            let system_value = self.settings_draft.system_prompt.trim().to_string();
            self.settings_draft.system_prompt = if system_value == DEFAULT_SYSTEM_PROMPT.trim() {
                String::new()
            } else {
                system_value
            };
            self.settings_draft.normalize();
            let key = self.key_draft.trim().to_string();
            if !key.is_empty() {
                if let Err(err) = storage::save_key(&key) {
                    self.show_toast(format!("{}: {err}", self.t("保存失败", "Save failed")));
                } else {
                    self.api_key = key;
                }
            }
            if let Err(err) = storage::save_config(&self.settings_draft) {
                self.show_toast(format!("{}: {err}", self.t("保存失败", "Save failed")));
            } else {
                self.config = self.settings_draft.clone();
                self.settings_open = false;
                if self.panel_visible {
                    self.start_translation();
                }
            }
        } else if cancel || !open {
            self.settings_open = false;
        }
    }

    pub fn audit_window(&mut self, ctx: &egui::Context) {
        if !self.audit_open {
            return;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.audit_open = false;
            return;
        }
        let mut open = true;
        let mut refresh = false;
        let mut clear = false;
        let mut delete_id: Option<String> = None;
        let zh = self.lang == Lang::Zh;
        let entries = &self.audit_entries;
        let (total_tokens, any_estimated) = storage::audit_token_totals(entries);
        let has_token_data = entries.iter().any(|entry| entry.total_tokens.is_some());
        let total_label = if has_token_data {
            let mut label = format!("{} tokens", storage::format_token_count(total_tokens));
            if any_estimated {
                label.push_str(if zh { "（含估算）" } else { " (est.)" });
            }
            label
        } else {
            "— tokens".to_string()
        };
        let mut selected = self.audit_selected;
        egui::Window::new(if zh { "AI 审计" } else { "AI Audit" })
            .open(&mut open)
            .collapsible(false)
            .default_size([860.0, 600.0])
            .show(ctx, |ui| {
                ui.set_min_width(800.0);
                ui.set_min_height(520.0);
                ui.horizontal(|ui| {
                    ui.label(format!(
                        "{} {} · {} {}",
                        entries.len(),
                        if zh { "条记录" } else { "records" },
                        if zh { "共计" } else { "total" },
                        total_label
                    ));
                    if ui.button(if zh { "刷新" } else { "Refresh" }).clicked() {
                        refresh = true;
                    }
                    if ui.button(if zh { "清空记录" } else { "Clear" }).clicked() {
                        clear = true;
                    }
                });
                ui.separator();
                if entries.is_empty() {
                    ui.label(RichText::new(if zh { "还没有请求记录" } else { "No requests yet" }).weak());
                    return;
                }
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2(300.0, 440.0),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ScrollArea::vertical()
                                .id_salt("audit_list")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    ui.set_width(290.0);
                                    for (index, entry) in entries.iter().enumerate().rev() {
                                        ui.horizontal(|ui| {
                                            let label = format!(
                                                "{} {} {}ms · {}",
                                                if entry.status == "ok" { "●" } else { "✕" },
                                                entry.preview.chars().take(18).collect::<String>(),
                                                entry.duration_ms,
                                                Self::audit_entry_tokens(entry)
                                            );
                                            if ui.selectable_label(selected == Some(index), label).clicked() {
                                                selected = Some(index);
                                            }
                                            if ui
                                                .small_button("×")
                                                .on_hover_text(if zh { "删除这条记录" } else { "Delete this record" })
                                                .clicked()
                                            {
                                                delete_id = Some(entry.id.clone());
                                            }
                                        });
                                    }
                                });
                        },
                    );
                    ui.separator();
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 440.0),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ScrollArea::vertical()
                                .id_salt("audit_detail")
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    if let Some(entry) = selected.and_then(|index| entries.get(index)) {
                                        ui.horizontal(|ui| {
                                            ui.label(format!(
                                                "{} · {} · {}ms · ts {} · {}",
                                                entry.model, entry.host, entry.duration_ms, entry.ts, entry.status
                                            ));
                                            if ui
                                                .small_button(if zh { "删除此条" } else { "Delete" })
                                                .clicked()
                                            {
                                                delete_id = Some(entry.id.clone());
                                            }
                                        });
                                        let estimate_note = if entry.tokens_estimated {
                                            if zh { "（估算）" } else { " (estimated)" }
                                        } else {
                                            ""
                                        };
                                        ui.label(format!(
                                            "Tokens: {}{}",
                                            Self::audit_entry_tokens(entry),
                                            estimate_note
                                        ));
                                        if let (Some(prompt), Some(completion)) =
                                            (entry.prompt_tokens, entry.completion_tokens)
                                        {
                                            ui.small(format!(
                                                "{} {} · {} {}",
                                                if zh { "输入" } else { "prompt" },
                                                storage::format_token_count(prompt),
                                                if zh { "输出" } else { "completion" },
                                                storage::format_token_count(completion)
                                            ));
                                        }
                                        if let Some(code) = &entry.code {
                                            ui.label(format!("code: {code}"));
                                        }
                                        ui.label(if zh { "系统提示词" } else { "System prompt" });
                                        ui.add(egui::Label::new(RichText::new(&entry.system).monospace()).wrap());
                                        ui.label(if zh { "用户消息" } else { "User message" });
                                        ui.add(egui::Label::new(RichText::new(&entry.user).monospace()).wrap());
                                        ui.label(if zh { "模型返回" } else { "Response" });
                                        ui.add(egui::Label::new(RichText::new(&entry.response).monospace()).wrap());
                                    }
                                });
                        },
                    );
                });
            });
        self.audit_selected = selected;
        self.audit_open = open;
        if let Some(id) = delete_id {
            let removed_index = self.audit_entries.iter().position(|entry| entry.id == id);
            if let Ok(mut log) = self.audit.lock() {
                log.delete(&id);
                self.audit_entries = log.entries.clone();
            }
            if let Some(index) = removed_index {
                if self.audit_selected == Some(index) {
                    self.audit_selected = if self.audit_entries.is_empty() {
                        None
                    } else {
                        Some(index.min(self.audit_entries.len() - 1))
                    };
                } else if let Some(selected_index) = self.audit_selected {
                    if selected_index > index {
                        self.audit_selected = Some(selected_index - 1);
                    }
                }
            }
        }
        if refresh {
            self.open_audit();
        }
        if clear {
            if let Ok(mut log) = self.audit.lock() {
                log.clear();
            }
            self.audit_entries.clear();
            self.audit_selected = None;
        }
    }

    pub fn file_dialog_window(&mut self, ctx: &egui::Context) {
        let Some(mut dialog) = self.file_dialog.take() else { return };
        let mut open = true;
        let mut confirm = false;
        let mut cancel = false;
        let zh = self.lang == Lang::Zh;
        let title = match dialog.kind {
            DialogKind::Open => if zh { "打开文件" } else { "Open file" },
            DialogKind::SaveAs => if zh { "另存为" } else { "Save as" },
        };
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.label(if zh { "文件路径" } else { "File path" });
                ui.add(TextEdit::singleline(&mut dialog.path).desired_width(f32::INFINITY));
                if !dialog.error.is_empty() {
                    ui.label(RichText::new(&dialog.error).color(Color32::from_rgb(210, 80, 60)));
                }
                let path = PathBuf::from(dialog.path.trim());
                let dir = if path.is_dir() {
                    path.clone()
                } else {
                    path.parent().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
                };
                let mut entries: Vec<(String, PathBuf)> = Vec::new();
                if let Ok(read) = fs::read_dir(&dir) {
                    for entry in read.flatten() {
                        let p = entry.path();
                        let name = p
                            .file_name()
                            .map(|n| n.to_string_lossy().to_string())
                            .unwrap_or_default();
                        if name.starts_with('.') {
                            continue;
                        }
                        entries.push((name, p));
                    }
                }
                entries.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
                ui.label(format!("{}: {}", if zh { "目录" } else { "Directory" }, dir.display()));
                ScrollArea::vertical().id_salt("file_list").max_height(240.0).show(ui, |ui| {
                    if let Some(parent) = dir.parent() {
                        if ui.button("..").clicked() {
                            dialog.path = parent.to_string_lossy().to_string();
                            dialog.error.clear();
                        }
                    }
                    for (name, entry_path) in entries {
                        let label = if entry_path.is_dir() { format!("{name}/") } else { name };
                        if ui.button(label).clicked() {
                            if entry_path.is_dir() {
                                dialog.path = entry_path.to_string_lossy().to_string();
                            } else {
                                dialog.path = entry_path.to_string_lossy().to_string();
                                match dialog.kind {
                                    DialogKind::Open => confirm = true,
                                    DialogKind::SaveAs => {}
                                }
                            }
                            dialog.error.clear();
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    let ok_label = match dialog.kind {
                        DialogKind::Open => if zh { "打开" } else { "Open" },
                        DialogKind::SaveAs => if zh { "保存" } else { "Save" },
                    };
                    if ui.button(ok_label).clicked() {
                        confirm = true;
                    }
                    if ui.button(if zh { "取消" } else { "Cancel" }).clicked() {
                        cancel = true;
                    }
                });
            });
        if confirm {
            match dialog.kind {
                DialogKind::Open => {
                    let path = PathBuf::from(dialog.path.trim());
                    if path.is_dir() {
                        dialog.error = if zh { "请选择文件".into() } else { "Choose a file".into() };
                        self.file_dialog = Some(dialog);
                    } else if let Err(err) = self.open_path(&path, true) {
                        let msg = match err.as_str() {
                            "TOO_LARGE" => if zh { "文件超过 5 MB，暂不支持打开" } else { "File is larger than 5 MB" },
                            "BINARY" => if zh { "这看起来不是文本文件" } else { "Not a text file" },
                            _ => if zh { "无法打开这个文件" } else { "Could not open this file" },
                        };
                        dialog.error = msg.to_string();
                        self.file_dialog = Some(dialog);
                    }
                }
                DialogKind::SaveAs => {
                    let path = PathBuf::from(dialog.path.trim());
                    let index = self.active;
                    if let Some(tab) = self.tabs.get_mut(index) {
                        tab.path = Some(path);
                    }
                    if self.write_tab(index) {
                        // ok
                    } else {
                        dialog.error = if zh { "保存失败" } else { "Save failed" }.into();
                        self.file_dialog = Some(dialog);
                    }
                }
            }
        } else if !cancel && open {
            self.file_dialog = Some(dialog);
        }
    }

    pub fn confirm_window(&mut self, ctx: &egui::Context) {
        let Some(confirm) = self.confirm.take() else { return };
        let mut choice: Option<u8> = None;
        let zh = self.lang == Lang::Zh;
        egui::Window::new(if zh { "未保存的更改" } else { "Unsaved changes" })
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!(
                    "{} {}",
                    if zh { "是否保存对「" } else { "Save changes to " },
                    confirm.name
                ));
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui.button(if zh { "保存" } else { "Save" }).clicked() {
                        choice = Some(0);
                    }
                    if ui.button(if zh { "不保存" } else { "Don't save" }).clicked() {
                        choice = Some(1);
                    }
                    if ui.button(if zh { "取消" } else { "Cancel" }).clicked() {
                        choice = Some(2);
                    }
                });
            });
        match choice {
            Some(0) => match confirm.action {
                PendingClose::Tab(id) => {
                    if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
                        let has_path = self.tabs[index].path.is_some();
                        let saved = self.save_tab(index, false);
                        if has_path && saved {
                            self.close_tab_now(id);
                        }
                    }
                }
                PendingClose::Quit => {
                    let count = self.tabs.len();
                    for index in 0..count {
                        if self.tabs.get(index).is_some_and(|tab| tab.dirty && tab.path.is_some()) {
                            self.write_tab(index);
                        }
                    }
                    if self.tabs.iter().all(|tab| !tab.dirty) {
                        self.closing = true;
                        self.save_session_now();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    } else {
                        self.closing = false;
                        self.show_toast(if zh {
                            "有未命名文件需要另存为".into()
                        } else {
                            "An untitled file needs Save As".into()
                        });
                    }
                }
            },
            Some(1) => match confirm.action {
                PendingClose::Tab(id) => self.close_tab_now(id),
                PendingClose::Quit => {
                    for tab in &mut self.tabs {
                        tab.dirty = false;
                    }
                    self.closing = true;
                    self.save_session_now();
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            },
            Some(2) | None => {
                self.confirm = Some(confirm);
            }
            _ => {}
        }
    }
}
