fn format_audit_time(ts: u64) -> String {
    storage::format_local_time(ts)
}

fn audit_section(ui: &mut Ui, title: &str, body: &str, p: theme::Palette, zh: bool) {
    ui.label(
        RichText::new(title)
            .size(11.5)
            .strong()
            .color(p.muted),
    );
    ui.add_space(5.0);
    egui::Frame::new()
        .fill(p.tabbar_bg)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let label_resp = ui.add(
                egui::Label::new(
                    RichText::new(if body.is_empty() { "—" } else { body })
                        .monospace()
                        .size(11.5)
                        .color(p.fg)
                        .line_height(Some(11.5 * 1.55)),
                )
                .wrap()
                .sense(Sense::click()),
            );
            theme::copy_context_menu(&label_resp, body, zh);
        });
    ui.add_space(9.0);
}

impl App {
    pub fn open_audit(&mut self) {
        if let Ok(mut log) = self.audit.lock() {
            log.reload();
            self.audit_entries = log.recent_entries(200);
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
        let p = theme::palette_ctx(ctx);
        let zh = self.lang == Lang::Zh;
        let screen = ctx.screen_rect();
        let dialog_w = (screen.width() * 0.92).min(620.0).max(300.0);
        let max_dialog_h = (screen.height() * 0.92).max(240.0);
        let content_w = (dialog_w - 48.0).max(220.0);
        let scroll_h = (max_dialog_h - 44.0 - 18.0 - 16.0 - 18.0 - 32.0).max(120.0);
        let mut save = false;
        let mut cancel = false;
        let mut focus_url = self.settings_focus_url;
        self.settings_focus_url = false;
        let title = if zh { "设置" } else { "Settings" };

        let frame = egui::Frame::new()
            .fill(p.bg)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin {
                left: 24,
                right: 24,
                top: 22,
                bottom: 22,
            });
        let modal = egui::Modal::new(egui::Id::new("settings_modal"))
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(90))
            .show(ctx, |ui| {
                ui.set_width(content_w);
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 0.0);
                ui.label(RichText::new(title).size(15.0).strong().color(p.fg));
                ui.add_space(16.0);

                ScrollArea::vertical()
                    .id_salt("settings_scroll")
                    .max_height(scroll_h)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.spacing_mut().item_spacing = egui::vec2(8.0, 5.0);
                        let label_color = p.muted;
                        let input_font = FontId::proportional(13.0);

                        ui.label(RichText::new(if zh { "接口地址" } else { "Endpoint" }).size(12.0).color(label_color));
                        theme::input_frame(ui, |ui| {
                            let output = TextEdit::singleline(&mut self.settings_draft.base_url)
                                .frame(false)
                                .margin(Margin::ZERO)
                                .font(input_font.clone())
                                .text_color(p.fg)
                                .desired_width(f32::INFINITY)
                                .show(ui);
                            theme::text_edit_context_menu(
                                &output,
                                &mut self.settings_draft.base_url,
                                zh,
                                false,
                            );
                            if focus_url {
                                output.response.request_focus();
                                focus_url = false;
                            }
                        });
                        ui.add_space(7.0);

                        ui.label(RichText::new(if zh { "模型" } else { "Model" }).size(12.0).color(label_color));
                        theme::input_frame(ui, |ui| {
                            let output = TextEdit::singleline(&mut self.settings_draft.model)
                                .frame(false)
                                .margin(Margin::ZERO)
                                .font(input_font.clone())
                                .text_color(p.fg)
                                .desired_width(f32::INFINITY)
                                .show(ui);
                            theme::text_edit_context_menu(
                                &output,
                                &mut self.settings_draft.model,
                                zh,
                                false,
                            );
                        });
                        ui.add_space(7.0);

                        ui.label(RichText::new("API Key").size(12.0).color(label_color));
                        let key_hint = if self.api_key.trim().is_empty() {
                            "sk-…".to_string()
                        } else if zh {
                            "已保存，留空则不修改".to_string()
                        } else {
                            "Saved — leave empty to keep it".to_string()
                        };
                        theme::input_frame(ui, |ui| {
                            let output = TextEdit::singleline(&mut self.key_draft)
                                .password(true)
                                .hint_text(RichText::new(key_hint).color(p.muted))
                                .frame(false)
                                .margin(Margin::ZERO)
                                .font(input_font.clone())
                                .text_color(p.fg)
                                .desired_width(f32::INFINITY)
                                .show(ui);
                            theme::text_edit_context_menu(&output, &mut self.key_draft, zh, true);
                        });
                        ui.add_space(7.0);

                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 12.0;
                            let col_w = ((ui.available_width() - 12.0) / 2.0).max(100.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(col_w, 0.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.set_width(col_w);
                                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 5.0);
                                    ui.label(
                                        RichText::new(if zh { "目标语言" } else { "Target language" })
                                            .size(12.0)
                                            .color(label_color),
                                    );
                                    theme::input_frame(ui, |ui| {
                                        egui::ComboBox::from_id_salt("set_target_lang")
                                            .selected_text(
                                                RichText::new(&self.settings_draft.target_lang)
                                                    .size(13.0)
                                                    .color(p.fg),
                                            )
                                            .width(ui.available_width())
                                            .show_ui(ui, |ui| {
                                                for lang in TARGET_LANGS {
                                                    ui.selectable_value(
                                                        &mut self.settings_draft.target_lang,
                                                        (*lang).to_string(),
                                                        *lang,
                                                    );
                                                }
                                            });
                                    });
                                },
                            );
                            ui.allocate_ui_with_layout(
                                egui::vec2(col_w, 0.0),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.set_width(col_w);
                                    ui.spacing_mut().item_spacing = egui::vec2(8.0, 5.0);
                                    ui.label(
                                        RichText::new(if zh { "翻译风格" } else { "Style" })
                                            .size(12.0)
                                            .color(label_color),
                                    );
                                    theme::input_frame(ui, |ui| {
                                        egui::ComboBox::from_id_salt("set_style")
                                            .selected_text(
                                                RichText::new(Self::style_label(
                                                    zh,
                                                    &self.settings_draft.style_preset,
                                                ))
                                                .size(13.0)
                                                .color(p.fg),
                                            )
                                            .width(ui.available_width())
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
                                },
                            );
                        });
                        ui.add_space(7.0);

                        ui.label(
                            RichText::new(if zh { "额外要求（可空）" } else { "Extra instructions (optional)" })
                                .size(12.0)
                                .color(label_color),
                        );
                        {
                            let mut layouter = |ui: &Ui, text: &str, wrap_width: f32| {
                                theme::layout_text(
                                    ui,
                                    text,
                                    wrap_width,
                                    FontId::proportional(13.0),
                                    p.fg,
                                    13.0 * 1.6,
                                )
                            };
                            theme::input_frame(ui, |ui| {
                                let output =
                                    TextEdit::multiline(&mut self.settings_draft.extra_instructions)
                                        .desired_rows(2)
                                        .desired_width(f32::INFINITY)
                                        .frame(false)
                                        .margin(Margin::ZERO)
                                        .font(input_font.clone())
                                        .text_color(p.fg)
                                        .layouter(&mut layouter)
                                        .show(ui);
                                theme::text_edit_context_menu(
                                    &output,
                                    &mut self.settings_draft.extra_instructions,
                                    zh,
                                    false,
                                );
                            });
                        }
                        ui.add_space(7.0);

                        let mut restore_prompt = false;
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                            ui.label(
                                RichText::new(if zh { "系统提示词" } else { "System prompt" })
                                    .size(12.0)
                                    .color(label_color),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if theme::button(
                                    ui,
                                    "set_restore_prompt",
                                    if zh { "恢复默认" } else { "Restore default" },
                                    theme::ButtonKind::Link,
                                    false,
                                )
                                .clicked()
                                {
                                    restore_prompt = true;
                                }
                            });
                        });
                        if restore_prompt {
                            self.settings_system_buf = DEFAULT_SYSTEM_PROMPT.to_string();
                        }
                        {
                            let mut layouter = |ui: &Ui, text: &str, wrap_width: f32| {
                                theme::layout_text(
                                    ui,
                                    text,
                                    wrap_width,
                                    FontId::monospace(12.0),
                                    p.fg,
                                    12.0 * 1.6,
                                )
                            };
                            theme::input_frame(ui, |ui| {
                                let output = TextEdit::multiline(&mut self.settings_system_buf)
                                    .desired_rows(11)
                                    .desired_width(f32::INFINITY)
                                    .frame(false)
                                    .margin(Margin::ZERO)
                                    .font(FontId::monospace(12.0))
                                    .text_color(p.fg)
                                    .layouter(&mut layouter)
                                    .show(ui);
                                theme::text_edit_context_menu(
                                    &output,
                                    &mut self.settings_system_buf,
                                    zh,
                                    false,
                                );
                            });
                        }
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(if zh {
                                "可用变量：{{sourceLang}} {{targetLang}} {{style}} {{extra}} {{glossary}}"
                            } else {
                                "Variables: {{sourceLang}} {{targetLang}} {{style}} {{extra}} {{glossary}}"
                            })
                            .size(11.0)
                            .color(p.muted),
                        );
                        ui.add_space(7.0);

                        ui.label(
                            RichText::new(if zh {
                                "术语表（每行：源 => 目标）"
                            } else {
                                "Glossary (one per line: source => target)"
                            })
                            .size(12.0)
                            .color(label_color),
                        );
                        {
                            let mut layouter = |ui: &Ui, text: &str, wrap_width: f32| {
                                theme::layout_text(
                                    ui,
                                    text,
                                    wrap_width,
                                    FontId::proportional(13.0),
                                    p.fg,
                                    13.0 * 1.6,
                                )
                            };
                            theme::input_frame(ui, |ui| {
                                let output = TextEdit::multiline(&mut self.settings_glossary)
                                    .desired_rows(3)
                                    .desired_width(f32::INFINITY)
                                    .frame(false)
                                    .margin(Margin::ZERO)
                                    .font(input_font.clone())
                                    .text_color(p.fg)
                                    .layouter(&mut layouter)
                                    .show(ui);
                                theme::text_edit_context_menu(
                                    &output,
                                    &mut self.settings_glossary,
                                    zh,
                                    false,
                                );
                            });
                        }
                    });

                ui.add_space(18.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if theme::button(
                        ui,
                        "set_save",
                        if zh { "保存" } else { "Save" },
                        theme::ButtonKind::Primary,
                        false,
                    )
                    .clicked()
                    {
                        save = true;
                    }
                    if theme::button(
                        ui,
                        "set_cancel",
                        if zh { "取消" } else { "Cancel" },
                        theme::ButtonKind::Outline,
                        false,
                    )
                    .clicked()
                    {
                        cancel = true;
                    }
                });
            });

        let should_close = modal.should_close();
        if save {
            self.settings_draft.glossary = storage::parse_glossary(&self.settings_glossary);
            self.settings_draft.base_url = self.settings_draft.base_url.trim().to_string();
            self.settings_draft.model = self.settings_draft.model.trim().to_string();
            self.settings_draft.extra_instructions = self.settings_draft.extra_instructions.trim().to_string();
            let system_value = self.settings_system_buf.trim().to_string();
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
                self.on_settings_saved();
            }
        } else if cancel || should_close {
            self.cancel_settings();
        }
    }

    pub fn audit_window(&mut self, ctx: &egui::Context) {
        if !self.audit_open {
            return;
        }
        let p = theme::palette_ctx(ctx);
        let zh = self.lang == Lang::Zh;
        let screen = ctx.screen_rect();
        let width = (screen.width() * 0.94).min(980.0).max(340.0);
        let height = (screen.height() * 0.86).min(680.0).max(300.0);
        let footer_h = 40.0;
        let header_h = 52.0;
        let body_h = (height - header_h - footer_h).max(80.0);
        let mut close = false;
        let mut refresh = false;
        let mut clear = false;
        let mut delete_id: Option<String> = None;
        let mut selected = self.audit_selected;
        let title = if zh { "AI 审计" } else { "AI Audit" };
        let refresh_label = if zh { "刷新" } else { "Refresh" };
        let clear_label = if zh { "清空记录" } else { "Clear" };
        let note_label = if zh { "记录只存在本机" } else { "Records stay on this machine" };
        let empty_label = if zh { "还没有请求记录" } else { "No requests yet" };
        let should_close;

        {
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
            let count_text = if zh {
                format!("{} 条记录 · 共计 {}", entries.len(), total_label)
            } else {
                format!("{} requests · total {}", entries.len(), total_label)
            };
            let frame = egui::Frame::new()
                .fill(p.bg)
                .stroke(Stroke::new(1.0, p.border))
                .corner_radius(CornerRadius::same(12))
                .inner_margin(Margin::ZERO);
            let modal = egui::Modal::new(egui::Id::new("audit_modal"))
                .frame(frame)
                .backdrop_color(Color32::from_black_alpha(90))
                .show(ctx, |ui| {
                    ui.set_width(width);
                    ui.set_height(height);
                    ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);

                    let header_resp = ui.allocate_ui_with_layout(
                        egui::vec2(width, header_h),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add_space(18.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2((width - 36.0).max(120.0), 24.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    ui.label(
                                        RichText::new(title).size(14.0).strong().color(p.fg),
                                    );
                                    ui.label(
                                        RichText::new(count_text).size(12.0).color(p.muted),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if theme::button(
                                            ui,
                                            "audit_close",
                                            "×",
                                            theme::ButtonKind::Header,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            close = true;
                                        }
                                        if theme::button(
                                            ui,
                                            "audit_refresh",
                                            refresh_label,
                                            theme::ButtonKind::Header,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            refresh = true;
                                        }
                                    });
                                },
                            );
                        },
                    );
                    let header_rect = header_resp.response.rect;
                    ui.painter().hline(
                        header_rect.x_range(),
                        header_rect.bottom() - 0.5,
                        Stroke::new(1.0, p.border),
                    );

                    ui.allocate_ui_with_layout(
                        egui::vec2(width, body_h),
                        Layout::left_to_right(Align::Min),
                        |ui| {
                            ui.spacing_mut().item_spacing = egui::vec2(0.0, 0.0);
                            let list_w = (width * 0.42)
                                .max(280.0)
                                .min((width - 180.0).max(160.0));
                            let list_resp = ui.allocate_ui_with_layout(
                                egui::vec2(list_w, body_h),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.set_width(list_w);
                                    ui.set_height(body_h);
                                    ScrollArea::vertical()
                                        .id_salt("audit_list")
                                        .max_height(body_h)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            egui::Frame::new()
                                                .inner_margin(Margin::symmetric(6, 6))
                                                .show(ui, |ui| {
                                                    let row_w = (list_w - 12.0).max(40.0);
                                                    ui.set_width(row_w);
                                                    if entries.is_empty() {
                                                        ui.add_space(12.0);
                                                        ui.label(
                                                            RichText::new(empty_label)
                                                                .size(12.0)
                                                                .color(p.muted),
                                                        );
                                                        return;
                                                    }
                                                    ui.spacing_mut().item_spacing =
                                                        egui::vec2(0.0, 0.0);
                                                    let font12 = FontId::proportional(12.0);
                                                    let font11 = FontId::proportional(11.0);
                                                    for (index, entry) in
                                                        entries.iter().enumerate().rev()
                                                    {
                                                        let (rect, _) = ui.allocate_exact_size(
                                                            egui::vec2(row_w, 30.0),
                                                            Sense::hover(),
                                                        );
                                                        let row_id =
                                                            ui.id().with(("audit_row", entry.id.as_str()));
                                                        let row_resp = ui.interact(
                                                            rect,
                                                            row_id,
                                                            Sense::click(),
                                                        );
                                                        let delete_rect = Rect::from_min_size(
                                                            egui::pos2(
                                                                rect.right() - 8.0 - 18.0,
                                                                rect.center().y - 9.0,
                                                            ),
                                                            egui::vec2(18.0, 18.0),
                                                        );
                                                        let delete_resp = ui.interact(
                                                            delete_rect,
                                                            row_id.with("delete"),
                                                            Sense::click(),
                                                        );
                                                        let is_selected = selected == Some(index);
                                                        if is_selected
                                                            || row_resp.hovered()
                                                            || delete_resp.hovered()
                                                        {
                                                            ui.painter().rect_filled(
                                                                rect,
                                                                CornerRadius::same(6),
                                                                p.tab_hover,
                                                            );
                                                        }
                                                        let center_y = rect.center().y;
                                                        let dot_color = if entry.status == "ok" {
                                                            p.success
                                                        } else {
                                                            p.danger
                                                        };
                                                        ui.painter().circle_filled(
                                                            egui::pos2(rect.left() + 11.5, center_y),
                                                            3.5,
                                                            dot_color,
                                                        );
                                                        let mut x = rect.left() + 8.0 + 7.0 + 8.0;
                                                        let time_text = format_audit_time(entry.ts);
                                                        let time_galley = theme::layout_no_wrap(
                                                            ui,
                                                            &time_text,
                                                            font12.clone(),
                                                            p.muted,
                                                        );
                                                        ui.painter().galley(
                                                            egui::pos2(
                                                                x,
                                                                center_y - time_galley.size().y / 2.0,
                                                            ),
                                                            time_galley.clone(),
                                                            p.muted,
                                                        );
                                                        x += time_galley.size().x + 8.0;

                                                        let del_color = if delete_resp.hovered() {
                                                            p.fg
                                                        } else {
                                                            p.muted
                                                        };
                                                        let del_galley = theme::layout_no_wrap(
                                                            ui,
                                                            "×",
                                                            FontId::proportional(14.0),
                                                            del_color,
                                                        );
                                                        ui.painter().galley(
                                                            delete_rect.center()
                                                                - del_galley.size() / 2.0,
                                                            del_galley,
                                                            del_color,
                                                        );

                                                        let mut right_x = delete_rect.left() - 8.0;
                                                        let ms_text =
                                                            format!("{}ms", entry.duration_ms);
                                                        let ms_galley = theme::layout_no_wrap(
                                                            ui,
                                                            &ms_text,
                                                            font11.clone(),
                                                            p.muted,
                                                        );
                                                        ui.painter().galley(
                                                            egui::pos2(
                                                                right_x - ms_galley.size().x,
                                                                center_y - ms_galley.size().y / 2.0,
                                                            ),
                                                            ms_galley.clone(),
                                                            p.muted,
                                                        );
                                                        right_x -= ms_galley.size().x + 8.0;

                                                        let tokens_text =
                                                            Self::audit_entry_tokens(entry);
                                                        let tokens_galley = theme::layout_no_wrap(
                                                            ui,
                                                            &tokens_text,
                                                            font11.clone(),
                                                            p.muted,
                                                        );
                                                        if right_x - tokens_galley.size().x > x + 16.0 {
                                                            ui.painter().galley(
                                                                egui::pos2(
                                                                    right_x - tokens_galley.size().x,
                                                                    center_y
                                                                        - tokens_galley.size().y / 2.0,
                                                                ),
                                                                tokens_galley.clone(),
                                                                p.muted,
                                                            );
                                                            right_x -= tokens_galley.size().x + 8.0;
                                                        }

                                                        let preview_w = (right_x - x).max(0.0);
                                                        if preview_w > 8.0 {
                                                            let preview_text = if entry.preview.is_empty() {
                                                                "—"
                                                            } else {
                                                                entry.preview.as_str()
                                                            };
                                                            let preview_galley = theme::elide(
                                                                ui,
                                                                preview_text,
                                                                font12.clone(),
                                                                p.fg,
                                                                preview_w,
                                                            );
                                                            ui.painter().galley(
                                                                egui::pos2(
                                                                    x,
                                                                    center_y
                                                                        - preview_galley.size().y / 2.0,
                                                                ),
                                                                preview_galley,
                                                                p.fg,
                                                            );
                                                        }
                                                        if delete_resp.clicked() {
                                                            delete_id = Some(entry.id.clone());
                                                        } else if row_resp.clicked() {
                                                            selected = Some(index);
                                                        }
                                                    }
                                                });
                                        });
                                },
                            );
                            let list_rect = list_resp.response.rect;
                            ui.painter().vline(
                                list_rect.right() - 0.5,
                                list_rect.y_range(),
                                Stroke::new(1.0, p.border),
                            );

                            let detail_w = (width - list_w).max(100.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2(detail_w, body_h),
                                Layout::top_down(Align::LEFT),
                                |ui| {
                                    ui.set_width(detail_w);
                                    ui.set_height(body_h);
                                    ScrollArea::vertical()
                                        .id_salt("audit_detail")
                                        .max_height(body_h)
                                        .auto_shrink([false, false])
                                        .show(ui, |ui| {
                                            egui::Frame::new()
                                                .inner_margin(Margin {
                                                    left: 18,
                                                    right: 18,
                                                    top: 14,
                                                    bottom: 30,
                                                })
                                                .show(ui, |ui| {
                                                    ui.set_width(ui.available_width().max(80.0));
                                                    ui.spacing_mut().item_spacing =
                                                        egui::vec2(8.0, 0.0);
                                                    if let Some(entry) =
                                                        selected.and_then(|idx| entries.get(idx))
                                                    {
                                                        let status_text = if entry.status == "ok" {
                                                            if zh { "成功" } else { "ok" }
                                                        } else {
                                                            if zh { "失败" } else { "failed" }
                                                        };
                                                        let mut meta = format!(
                                                            "{}  ·  {}  ·  {} ms  ·  {}  ·  {}  ·  #{}",
                                                            format_audit_time(entry.ts),
                                                            status_text,
                                                            entry.duration_ms,
                                                            entry.model,
                                                            entry.host,
                                                            entry.attempt
                                                        );
                                                        if let Some(code) = &entry.code {
                                                            meta.push_str("  ·  ");
                                                            meta.push_str(code);
                                                        }
                                                        let mut delete_this = false;
                                                        ui.with_layout(
                                                            Layout::right_to_left(Align::Min),
                                                            |ui| {
                                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                                if theme::button(
                                                                    ui,
                                                                    ("audit_detail_delete", entry.id.as_str()),
                                                                    if zh { "删除此条" } else { "Delete" },
                                                                    theme::ButtonKind::Header,
                                                                    false,
                                                                )
                                                                .clicked()
                                                                {
                                                                    delete_this = true;
                                                                }
                                                                ui.with_layout(
                                                                    Layout::left_to_right(Align::Min),
                                                                    |ui| {
                                                                        ui.add(
                                                                            egui::Label::new(
                                                                                RichText::new(&meta)
                                                                                    .size(12.0)
                                                                                    .color(p.muted),
                                                                            )
                                                                            .wrap(),
                                                                        );
                                                                    },
                                                                );
                                                            },
                                                        );
                                                        if delete_this {
                                                            delete_id = Some(entry.id.clone());
                                                        }
                                                        let estimate_note = if entry.tokens_estimated {
                                                            if zh { "（估算）" } else { " (estimated)" }
                                                        } else {
                                                            ""
                                                        };
                                                        let mut token_line = match entry.total_tokens {
                                                            Some(total) => format!(
                                                                "Tokens: {}{}{}",
                                                                if entry.tokens_estimated { "~" } else { "" },
                                                                storage::format_token_count(total),
                                                                estimate_note
                                                            ),
                                                            None => "Tokens: —".to_string(),
                                                        };
                                                        if let (Some(prompt), Some(completion)) =
                                                            (entry.prompt_tokens, entry.completion_tokens)
                                                        {
                                                            token_line.push_str(&format!(
                                                                "  ·  {} {}  ·  {} {}",
                                                                if zh { "输入" } else { "prompt" },
                                                                storage::format_token_count(prompt),
                                                                if zh { "输出" } else { "completion" },
                                                                storage::format_token_count(completion)
                                                            ));
                                                        }
                                                        ui.add_space(8.0);
                                                        ui.label(
                                                            RichText::new(token_line)
                                                                .size(12.0)
                                                                .color(p.muted),
                                                        );
                                                        ui.add_space(12.0);
                                                        audit_section(
                                                            ui,
                                                            if zh { "系统提示词" } else { "SYSTEM PROMPT" },
                                                            &entry.system,
                                                            p,
                                                            zh,
                                                        );
                                                        audit_section(
                                                            ui,
                                                            if zh { "用户消息" } else { "USER MESSAGE" },
                                                            &entry.user,
                                                            p,
                                                            zh,
                                                        );
                                                        audit_section(
                                                            ui,
                                                            if zh { "模型返回" } else { "RESPONSE" },
                                                            &entry.response,
                                                            p,
                                                            zh,
                                                        );
                                                    }
                                                });
                                        });
                                },
                            );
                        },
                    );

                    let footer_resp = ui.allocate_ui_with_layout(
                        egui::vec2(width, footer_h),
                        Layout::left_to_right(Align::Center),
                        |ui| {
                            ui.add_space(12.0);
                            ui.allocate_ui_with_layout(
                                egui::vec2((width - 24.0).max(120.0), 24.0),
                                Layout::left_to_right(Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 8.0;
                                    ui.label(
                                        RichText::new(note_label).size(11.5).color(p.muted),
                                    );
                                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                        if theme::button(
                                            ui,
                                            "audit_clear",
                                            clear_label,
                                            theme::ButtonKind::Header,
                                            false,
                                        )
                                        .clicked()
                                        {
                                            clear = true;
                                        }
                                    });
                                },
                            );
                        },
                    );
                    let footer_rect = footer_resp.response.rect;
                    ui.painter().hline(
                        footer_rect.x_range(),
                        footer_rect.top() + 0.5,
                        Stroke::new(1.0, p.border),
                    );
                });
            should_close = modal.should_close();
        }

        self.audit_selected = selected;
        if close || should_close {
            self.audit_open = false;
        }
        if let Some(id) = delete_id {
            let removed_index = self.audit_entries.iter().position(|entry| entry.id == id);
            if let Ok(mut log) = self.audit.lock() {
                log.delete(&id);
                self.audit_entries = log.recent_entries(200);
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
            self.clear_confirm = true;
        }
        if self.clear_confirm {
            self.clear_confirm_window(ctx);
        }
    }

    pub fn confirm_window(&mut self, ctx: &egui::Context) {
        let Some(confirm) = self.confirm.take() else { return };
        let p = theme::palette_ctx(ctx);
        let zh = self.lang == Lang::Zh;
        let screen = ctx.screen_rect();
        let dialog_w = (screen.width() * 0.92).min(440.0).max(300.0);
        let content_w = (dialog_w - 48.0).max(220.0);
        let mut choice: Option<u8> = None;
        let title = if zh { "未保存的更改" } else { "Unsaved changes" };
        let message = if zh {
            format!("是否保存对「{}」的更改？", confirm.name)
        } else {
            format!("Do you want to save the changes to “{}”?", confirm.name)
        };
        let detail = if zh {
            "如果不保存，你的更改将会丢失。"
        } else {
            "Your changes will be lost if you don’t save them."
        };
        let frame = egui::Frame::new()
            .fill(p.bg)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin {
                left: 24,
                right: 24,
                top: 22,
                bottom: 22,
            });
        let modal = egui::Modal::new(egui::Id::new("confirm_modal"))
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(90))
            .show(ctx, |ui| {
                ui.set_width(content_w);
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 0.0);
                ui.label(RichText::new(title).size(15.0).strong().color(p.fg));
                ui.add_space(12.0);
                ui.add(
                    egui::Label::new(RichText::new(message).size(13.0).color(p.fg)).wrap(),
                );
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(RichText::new(detail).size(12.0).color(p.muted)).wrap(),
                );
                ui.add_space(18.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if theme::button(
                        ui,
                        "confirm_save",
                        if zh { "保存" } else { "Save" },
                        theme::ButtonKind::Primary,
                        false,
                    )
                    .clicked()
                    {
                        choice = Some(0);
                    }
                    if theme::button(
                        ui,
                        "confirm_discard",
                        if zh { "不保存" } else { "Don't Save" },
                        theme::ButtonKind::Outline,
                        false,
                    )
                    .clicked()
                    {
                        choice = Some(1);
                    }
                    if theme::button(
                        ui,
                        "confirm_cancel",
                        if zh { "取消" } else { "Cancel" },
                        theme::ButtonKind::Outline,
                        false,
                    )
                    .clicked()
                    {
                        choice = Some(2);
                    }
                });
            });
        let mc = modal.should_close();
        if mc && choice.is_none() {
            choice = Some(2);
        }
        if choice.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) {
            choice = Some(0);
        }
        match choice {
            Some(0) => match confirm.action {
                PendingClose::Tab(id) => {
                    if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
                        if self.tabs[index].path.is_some() {
                            if self.write_tab(index) {
                                self.close_tab_now(id);
                            }
                        } else {
                            self.request_save(index, false, SavePurpose::CloseTab);
                        }
                    }
                }
                PendingClose::Quit => {
                    if let Some(index) = self
                        .tabs
                        .iter()
                        .position(|tab| Some(tab.id) == confirm.tab_id)
                    {
                        if self.tabs[index].path.is_some() {
                            if self.write_tab(index) {
                                self.advance_quit(ctx);
                            } else {
                                self.abort_quit();
                            }
                        } else {
                            self.request_save(index, false, SavePurpose::Quit);
                        }
                    } else {
                        self.advance_quit(ctx);
                    }
                }
            },
            Some(1) => match confirm.action {
                PendingClose::Tab(id) => self.close_tab_now(id),
                PendingClose::Quit => {
                    if let Some(tab) = self
                        .tabs
                        .iter_mut()
                        .find(|tab| Some(tab.id) == confirm.tab_id)
                    {
                        tab.dirty = false;
                    }
                    self.advance_quit(ctx);
                }
            },
            Some(2) => match confirm.action {
                PendingClose::Tab(_) => {}
                PendingClose::Quit => self.abort_quit(),
            },
            None => {
                // Still waiting for the user's decision: keep the modal open.
                self.confirm = Some(confirm);
            }
            _ => {}
        }
    }

    fn clear_confirm_window(&mut self, ctx: &egui::Context) {
        let p = theme::palette_ctx(ctx);
        let zh = self.lang == Lang::Zh;
        let mut choice: Option<u8> = None;
        let message = if zh {
            "确定清空全部请求记录？"
        } else {
            "Clear all request records?"
        };
        let frame = egui::Frame::new()
            .fill(p.bg)
            .stroke(Stroke::new(1.0, p.border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin {
                left: 24,
                right: 24,
                top: 22,
                bottom: 22,
            });
        let modal = egui::Modal::new(egui::Id::new("audit_clear_confirm"))
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha(90))
            .show(ctx, |ui| {
                ui.set_width(360.0);
                ui.spacing_mut().item_spacing = egui::vec2(8.0, 0.0);
                ui.label(
                    RichText::new(if zh { "清空记录" } else { "Clear records" })
                        .size(15.0)
                        .strong()
                        .color(p.fg),
                );
                ui.add_space(12.0);
                ui.add(egui::Label::new(RichText::new(message).size(13.0).color(p.fg)).wrap());
                ui.add_space(18.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if theme::button(
                        ui,
                        "audit_clear_yes",
                        if zh { "清空" } else { "Clear" },
                        theme::ButtonKind::Primary,
                        false,
                    )
                    .clicked()
                    {
                        choice = Some(0);
                    }
                    if theme::button(
                        ui,
                        "audit_clear_no",
                        if zh { "取消" } else { "Cancel" },
                        theme::ButtonKind::Outline,
                        false,
                    )
                    .clicked()
                    {
                        choice = Some(1);
                    }
                });
            });
        if modal.should_close() && choice.is_none() {
            choice = Some(1);
        }
        if choice == Some(0) {
            if let Ok(mut log) = self.audit.lock() {
                log.clear();
            }
            self.audit_entries.clear();
            self.audit_selected = None;
            self.clear_confirm = false;
        } else if choice.is_some() || modal.should_close() {
            self.clear_confirm = false;
        }
    }
}
