use crate::scroll::{build_anchors, map_scroll_top};
use crate::theme;
use crate::storage::{
    self, AuditEntry, AuditLog, BlockCache, Config, GlossaryEntry, SessionState,
};
use crate::translate::{
    BlockPhase, DEFAULT_SYSTEM_PROMPT, PlanBlock, STYLE_IDS, TARGET_LANGS, TranslateEvent,
    spawn_translation,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, TextEdit, Ui,
};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc::Receiver};
use std::time::{Duration, Instant};

const MAX_FILE_BYTES: u64 = 5 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Zh,
    En,
}

impl Lang {
    pub fn from_env() -> Self {
        let raw = std::env::var("LANG").unwrap_or_default().to_ascii_lowercase();
        if raw.starts_with("zh") { Lang::Zh } else { Lang::En }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BlockUiState {
    Pending,
    Streaming,
    Done,
    Error,
}

#[derive(Clone)]
pub struct PanelBlock {
    pub id: String,
    pub line: usize,
    pub end_line: usize,
    pub char_start: usize,
    pub char_end: usize,
    pub source: String,
    pub translated: String,
    pub state: BlockUiState,
}

impl PanelBlock {
    pub fn display_text(&self) -> &str {
        match self.state {
            BlockUiState::Pending => &self.source,
            BlockUiState::Streaming => {
                if self.translated.is_empty() { &self.source } else { &self.translated }
            }
            BlockUiState::Done => &self.translated,
            BlockUiState::Error => &self.source,
        }
    }
}

pub struct Tab {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub name: String,
    pub content: String,
    pub eol_crlf: bool,
    pub dirty: bool,
}

pub struct ActiveTranslation {
    pub doc_id: u64,
    pub rx: Receiver<TranslateEvent>,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Default)]
pub struct SyncState {
    pub last_editor: Option<f32>,
    pub last_panel: Option<f32>,
    pub pending_editor: Option<f32>,
    pub pending_panel: Option<f32>,
    pub need_align_panel: bool,
    pub editor_max: f32,
    pub panel_max: f32,
    pub editor_blocks: Vec<(f32, f32)>,
    pub panel_blocks: Vec<(f32, f32)>,
}

#[derive(Clone)]
pub enum DialogKind {
    Open,
    SaveAs,
}

pub struct FileDialogState {
    pub kind: DialogKind,
    pub path: String,
    pub error: String,
}

pub enum PendingClose {
    Tab(u64),
    Quit,
}

pub struct ConfirmState {
    pub tab_id: Option<u64>,
    pub name: String,
    pub action: PendingClose,
}

pub struct App {
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub next_tab_id: u64,
    pub next_doc_id: u64,
    pub untitled_seq: u64,
    pub config: Config,
    pub api_key: String,
    pub cache: Arc<Mutex<BlockCache>>,
    pub audit: Arc<Mutex<AuditLog>>,
    pub panel_visible: bool,
    pub panel_blocks: Vec<PanelBlock>,
    pub panel_message: String,
    pub translation: Option<ActiveTranslation>,
    pub translation_errors: usize,
    pub retranslate_at: Option<Instant>,
    pub last_translated_content: String,
    pub sync: SyncState,
    pub frame_editor_offset: f32,
    pub frame_panel_offset: f32,
    pub editor_max: f32,
    pub panel_max: f32,
    pub editor_blocks_screen: Vec<(f32, f32)>,
    pub editor_inner_top: f32,
    pub cursor_index: usize,
    pub caret_activity: f64,
    pub settings_open: bool,
    pub settings_draft: Config,
    pub settings_glossary: String,
    pub key_draft: String,
    pub audit_open: bool,
    pub audit_entries: Vec<AuditEntry>,
    pub audit_selected: Option<usize>,
    pub menu_open: bool,
    pub file_dialog: Option<FileDialogState>,
    pub confirm: Option<ConfirmState>,
    pub pending_jump_line: Option<usize>,
    pub toast: Option<(String, Instant)>,
    pub lang: Lang,
    pub font_size: f32,
    pub session_save_at: Option<Instant>,
    pub closing: bool,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        setup_fonts(&cc.egui_ctx);
        crate::theme::install(&cc.egui_ctx);
        let mut config = storage::load_config();
        config.normalize();
        let api_key = storage::load_key();
        let cache = Arc::new(Mutex::new(BlockCache::load()));
        let audit = Arc::new(Mutex::new(AuditLog::new()));
        let saved = storage::load_session();
        let lang = match saved.lang.as_deref() {
            Some("zh-CN") | Some("zh") => Lang::Zh,
            Some("en") => Lang::En,
            _ => Lang::from_env(),
        };
        let mut app = Self {
            tabs: Vec::new(),
            active: 0,
            next_tab_id: 1,
            next_doc_id: 1,
            untitled_seq: 0,
            settings_draft: config.clone(),
            config,
            api_key,
            cache,
            audit,
            panel_visible: false,
            panel_blocks: Vec::new(),
            panel_message: String::new(),
            translation: None,
            translation_errors: 0,
            retranslate_at: None,
            last_translated_content: String::new(),
            sync: SyncState::default(),
            frame_editor_offset: 0.0,
            frame_panel_offset: 0.0,
            editor_max: 0.0,
            panel_max: 0.0,
            editor_blocks_screen: Vec::new(),
            editor_inner_top: 0.0,
            cursor_index: 0,
            caret_activity: 0.0,
            settings_open: false,
            settings_glossary: String::new(),
            key_draft: String::new(),
            audit_open: false,
            audit_entries: Vec::new(),
            audit_selected: None,
            menu_open: false,
            file_dialog: None,
            confirm: None,
            pending_jump_line: None,
            toast: None,
            lang,
            font_size: saved.font_size.unwrap_or(15.0).clamp(10.0, 30.0),
            session_save_at: None,
            closing: false,
        };

        let mut opened: Vec<String> = saved.files.clone();
        let cli_args: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with('-')).collect();
        for arg in cli_args {
            if !opened.contains(&arg) {
                opened.push(arg);
            }
        }
        for file in opened {
            let _ = app.open_path(Path::new(&file), false);
        }
        if app.tabs.is_empty() {
            app.new_tab();
        } else {
            let active = saved.active.min(app.tabs.len().saturating_sub(1));
            app.activate_index(active, false);
        }
        app
    }

    pub fn t(&self, zh: &'static str, en: &'static str) -> &'static str {
        if self.lang == Lang::Zh { zh } else { en }
    }

    pub fn active_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.active)
    }

    pub fn active_tab_mut(&mut self) -> Option<&mut Tab> {
        self.tabs.get_mut(self.active)
    }

    pub fn new_tab(&mut self) {
        self.untitled_seq += 1;
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        let name = format!("{} {}", self.t("未命名", "Untitled"), self.untitled_seq);
        self.tabs.push(Tab {
            id,
            path: None,
            name,
            content: String::new(),
            eol_crlf: false,
            dirty: false,
        });
        self.activate_index(self.tabs.len() - 1, false);
    }

    pub fn activate_index(&mut self, index: usize, retranslate: bool) {
        if index >= self.tabs.len() {
            return;
        }
        let changed = self.active != index;
        self.active = index;
        let tab_id = self.tabs[index].id;
        self.sync.pending_editor = Some(0.0);
        self.sync.last_editor = None;
        self.sync.last_panel = None;
        self.sync.need_align_panel = true;
        self.mark_session_changed();
        if changed || retranslate {
            if self.panel_visible {
                if self.sync.last_panel.is_some() || retranslate || tab_id != 0 {
                    self.retranslate_at = Some(Instant::now());
                }
            }
        }
    }

    pub fn activate_tab(&mut self, id: u64) {
        if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
            if index != self.active {
                self.activate_index(index, false);
            }
        }
    }

    pub fn open_path(&mut self, path: &Path, activate: bool) -> Result<(), String> {
        let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        if let Some(index) = self.tabs.iter().position(|tab| {
            tab.path.as_ref().is_some_and(|p| {
                p == &canonical || p == path || fs::canonicalize(p).map(|c| c == canonical).unwrap_or(false)
            })
        }) {
            if activate {
                self.activate_index(index, false);
            }
            return Ok(());
        }
        let file = read_text_file(&canonical)?;
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(Tab {
            id,
            path: Some(canonical),
            name: file.name,
            content: file.content,
            eol_crlf: file.crlf,
            dirty: false,
        });
        if activate {
            self.activate_index(self.tabs.len() - 1, false);
        }
        Ok(())
    }

    pub fn save_tab(&mut self, index: usize, force_dialog: bool) -> bool {
        let Some(tab) = self.tabs.get(index) else { return false };
        let needs_dialog = force_dialog || tab.path.is_none();
        if needs_dialog {
            let suggested = tab
                .path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| format!("{}.txt", tab.name));
            self.file_dialog = Some(FileDialogState {
                kind: DialogKind::SaveAs,
                path: suggested,
                error: String::new(),
            });
            return false;
        }
        self.write_tab(index)
    }

    pub fn write_tab(&mut self, index: usize) -> bool {
        let Some(tab) = self.tabs.get_mut(index) else { return false };
        let Some(path) = tab.path.clone() else { return false };
        match write_text_file(&path, &tab.content, tab.eol_crlf) {
            Ok(()) => {
                tab.dirty = false;
                tab.name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| tab.name.clone());
                self.mark_session_changed();
                true
            }
            Err(err) => {
                self.show_toast(format!("{}: {err}", self.t("保存失败", "Save failed")));
                false
            }
        }
    }

    pub fn close_tab_request(&mut self, id: u64) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else { return };
        let tab = &self.tabs[index];
        if tab.dirty {
            let name = tab.name.clone();
            self.confirm = Some(ConfirmState {
                tab_id: Some(id),
                name,
                action: PendingClose::Tab(id),
            });
            return;
        }
        self.close_tab_now(id);
    }

    pub fn close_tab_now(&mut self, id: u64) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else { return };
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.new_tab();
            return;
        }
        if self.active >= self.tabs.len() {
            self.activate_index(self.tabs.len() - 1, true);
        } else if index < self.active {
            self.active -= 1;
        } else if index == self.active {
            self.activate_index(index.min(self.tabs.len() - 1), true);
        }
        self.mark_session_changed();
    }

    pub fn show_toast(&mut self, text: String) {
        self.toast = Some((text, Instant::now()));
    }

    pub fn mark_session_changed(&mut self) {
        self.session_save_at = Some(Instant::now());
    }

    pub fn save_session_now(&mut self) {
        let state = SessionState {
            files: self
                .tabs
                .iter()
                .filter_map(|tab| tab.path.as_ref().map(|p| p.to_string_lossy().to_string()))
                .collect(),
            active: self.active.min(self.tabs.len().saturating_sub(1)),
            font_size: Some(self.font_size),
            lang: Some(if self.lang == Lang::Zh { "zh-CN".into() } else { "en".into() }),
        };
        storage::save_session(&state);
    }

    pub fn start_translation(&mut self) {
        if !self.panel_visible {
            return;
        }
        if self.api_key.trim().is_empty() {
            self.open_settings();
            return;
        }
        let Some(tab) = self.active_tab() else { return };
        let text = tab.content.clone();
        if self.translation.as_ref().is_some_and(|t| {
            t.doc_id > 0 && !t.cancel.load(Ordering::SeqCst)
        }) {
            // Cancel previous work; the old receiver is dropped below.
            let _ = self.translation.as_ref().map(|t| t.cancel.store(true, Ordering::SeqCst));
        }
        self.translation = None;
        self.last_translated_content = text.clone();
        self.retranslate_at = None;
        self.translation_errors = 0;

        if text.trim().is_empty() {
            self.panel_blocks.clear();
            self.panel_message = self.t("这里没有可翻译的内容。", "Nothing to translate here.").to_string();
            self.sync.need_align_panel = true;
            return;
        }
        self.panel_message.clear();
        let doc_id = self.next_doc_id;
        self.next_doc_id += 1;
        let (rx, cancel) = spawn_translation(
            doc_id,
            text,
            self.config.clone(),
            self.api_key.clone(),
            Arc::clone(&self.cache),
            Arc::clone(&self.audit),
        );
        self.translation = Some(ActiveTranslation { doc_id, rx, cancel });
    }

    pub fn cancel_translation(&mut self) {
        if let Some(active) = self.translation.take() {
            active.cancel.store(true, Ordering::SeqCst);
        }
    }

    pub fn toggle_panel(&mut self) {
        self.panel_visible = !self.panel_visible;
        if !self.panel_visible {
            self.cancel_translation();
            return;
        }
        if self.api_key.trim().is_empty() {
            self.open_settings();
            if self.api_key.trim().is_empty() {
                self.panel_visible = false;
                return;
            }
        }
        self.start_translation();
    }

    pub fn open_settings(&mut self) {
        self.settings_draft = self.config.clone();
        self.settings_glossary = self
            .config
            .glossary
            .iter()
            .map(|e| format!("{} => {}", e.from, e.to))
            .collect::<Vec<_>>()
            .join("\n");
        self.key_draft.clear();
        self.settings_open = true;
    }

    pub fn process_translation_events(&mut self, ctx: &egui::Context) {
        let mut events: Vec<TranslateEvent> = Vec::new();
        let mut finished = false;
        if let Some(active) = &self.translation {
            loop {
                match active.rx.try_recv() {
                    Ok(event) => {
                        if matches!(event, TranslateEvent::Complete { .. }) {
                            finished = true;
                        }
                        events.push(event);
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        finished = true;
                        break;
                    }
                }
            }
        }
        for event in events {
            match event {
                TranslateEvent::Plan { doc_id: _, blocks, total: _ } => {
                    self.apply_plan(blocks);
                    self.sync.need_align_panel = true;
                }
                TranslateEvent::Block { doc_id: _, id, phase, text, code: _ } => {
                    let Some(block) = self.panel_blocks.iter_mut().find(|b| b.id == id) else { continue };
                    match phase {
                        BlockPhase::Start => {
                            block.state = BlockUiState::Streaming;
                            block.translated.clear();
                        }
                        BlockPhase::Done => {
                            block.state = BlockUiState::Done;
                            block.translated = text.unwrap_or_else(|| block.source.clone());
                            self.sync.need_align_panel = true;
                        }
                        BlockPhase::Error => {
                            block.state = BlockUiState::Error;
                            self.sync.need_align_panel = true;
                        }
                    }
                }
                TranslateEvent::Delta { doc_id: _, id, text } => {
                    if let Some(block) = self.panel_blocks.iter_mut().find(|b| b.id == id) {
                        block.translated.push_str(&text);
                        block.state = BlockUiState::Streaming;
                        self.sync.need_align_panel = true;
                    }
                }
                TranslateEvent::Complete { doc_id: _, cancelled: _, errors } => {
                    if errors > 0 {
                        self.translation_errors = errors;
                        let msg = format!(
                            "{} {errors}",
                            self.t("段翻译失败，见 AI 审计", "block(s) failed, see AI audit")
                        );
                        self.toast = Some((msg, Instant::now()));
                    }
                }
            }
        }
        if finished {
            self.translation = None;
        }
        if self.panel_visible {
            ctx.request_repaint_after(Duration::from_millis(50));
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
        }
    }

    fn apply_plan(&mut self, blocks: Vec<PlanBlock>) {
        self.panel_blocks = blocks
            .into_iter()
            .map(|block| PanelBlock {
                id: block.id,
                line: block.line,
                end_line: block.end_line,
                char_start: block.char_start,
                char_end: block.char_end,
                source: block.source,
                translated: String::new(),
                state: BlockUiState::Pending,
            })
            .collect();
    }

    pub fn build_scroll_anchors(&self) -> Option<Vec<(f32, f32)>> {
        if self.sync.editor_blocks.len() != self.panel_blocks.len()
            || self.sync.panel_blocks.len() != self.panel_blocks.len()
        {
            return None;
        }
        let mut pairs = Vec::with_capacity(self.panel_blocks.len() * 2);
        for index in 0..self.panel_blocks.len() {
            let e = self.sync.editor_blocks[index];
            let p = self.sync.panel_blocks[index];
            pairs.push((e.0, p.0));
            pairs.push((e.1, p.1));
        }
        Some(pairs)
    }

    pub fn finish_scroll_sync(&mut self, ctx: &egui::Context, applied_editor: Option<f32>, applied_panel: Option<f32>) {
        let e_off = self.frame_editor_offset;
        let p_off = self.frame_panel_offset;
        let user_editor = self
            .sync
            .last_editor
            .is_some_and(|prev| (prev - e_off).abs() > 0.5)
            && applied_editor.is_none();
        let user_panel = self
            .sync
            .last_panel
            .is_some_and(|prev| (prev - p_off).abs() > 0.5)
            && applied_panel.is_none();

        if self.panel_visible {
            if let Some(pairs) = self.build_scroll_anchors() {
                if user_editor || (user_panel && user_editor) {
                    let anchors = build_anchors(&pairs, self.editor_max, self.panel_max);
                    let target = map_scroll_top(e_off, &anchors);
                    if (target - p_off).abs() > 0.5 {
                        self.sync.pending_panel = Some(target);
                        ctx.request_repaint();
                    }
                    self.sync.need_align_panel = false;
                } else if user_panel {
                    let reversed: Vec<(f32, f32)> = pairs.iter().map(|&(e, p)| (p, e)).collect();
                    let anchors = build_anchors(&reversed, self.panel_max, self.editor_max);
                    let target = map_scroll_top(p_off, &anchors);
                    if (target - e_off).abs() > 0.5 {
                        self.sync.pending_editor = Some(target);
                        ctx.request_repaint();
                    }
                    self.sync.need_align_panel = false;
                } else if self.sync.need_align_panel {
                    let anchors = build_anchors(&pairs, self.editor_max, self.panel_max);
                    let target = map_scroll_top(e_off, &anchors);
                    if (target - p_off).abs() > 0.5 {
                        self.sync.pending_panel = Some(target);
                        ctx.request_repaint();
                    }
                    self.sync.need_align_panel = false;
                }
            }
        }
        self.sync.last_editor = Some(e_off);
        self.sync.last_panel = Some(p_off);
    }
}

struct FilePayload {
    name: String,
    content: String,
    crlf: bool,
}

fn read_text_file(path: &Path) -> Result<FilePayload, String> {
    let metadata = fs::metadata(path).map_err(|_| "OPEN")?;
    if metadata.len() > MAX_FILE_BYTES {
        return Err("TOO_LARGE".into());
    }
    let bytes = fs::read(path).map_err(|_| "OPEN")?;
    if bytes.contains(&0) {
        return Err("BINARY".into());
    }
    let mut content = String::from_utf8_lossy(&bytes).to_string();
    if content.starts_with('\u{feff}') {
        content.remove(0);
    }
    let crlf = content.contains("\r\n");
    let content = if crlf { content.replace("\r\n", "\n") } else { content.replace('\r', "\n") };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    Ok(FilePayload { name, content, crlf })
}

fn write_text_file(path: &Path, content: &str, crlf: bool) -> std::io::Result<()> {
    let output = if crlf { content.replace('\n', "\r\n") } else { content.to_string() };
    fs::write(path, output)
}

pub fn setup_fonts(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();

    fn load_first(
        fonts: &mut egui::FontDefinitions,
        key: &str,
        candidates: &[(&'static str, u32)],
    ) -> Option<&'static str> {
        for (path, index) in candidates {
            if let Ok(bytes) = fs::read(path) {
                let mut data = egui::FontData::from_owned(bytes);
                data.index = *index;
                fonts.font_data.insert(key.to_string(), Arc::new(data));
                return Some(path);
            }
        }
        None
    }

    // Match the original CSS font stacks:
    // UI:  -apple-system, BlinkMacSystemFont, "Segoe UI", "PingFang SC",
    //      "Microsoft YaHei", "Noto Sans CJK SC", sans-serif
    // Mono: ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, monospace
    let ui_candidates: &[(&str, u32)] = &[
        ("C:\\Windows\\Fonts\\segoeui.ttf", 0),
        ("/System/Library/Fonts/SFNS.ttf", 0),
        ("/System/Library/Fonts/Helvetica.ttc", 0),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf", 0),
        ("/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf", 0),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
    ];
    let mono_candidates: &[(&str, u32)] = &[
        ("C:\\Windows\\Fonts\\consola.ttf", 0),
        ("/System/Library/Fonts/Menlo.ttc", 0),
        ("/System/Library/Fonts/SFNSMono.ttf", 0),
        ("/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf", 0),
        ("/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf", 0),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
    ];
    let cjk_candidates: &[(&str, u32)] = &[
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc", 0),
        ("/usr/share/fonts/truetype/arphic/uming.ttc", 0),
        ("C:\\Windows\\Fonts\\msyh.ttc", 0),
        ("/System/Library/Fonts/PingFang.ttc", 0),
    ];
    let symbol_candidates: &[(&str, u32)] = &[
        ("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 0),
        ("/usr/share/fonts/truetype/freefont/FreeSerif.ttf", 0),
        ("C:\\Windows\\Fonts\\seguisym.ttf", 0),
        ("/System/Library/Fonts/Apple Symbols.ttf", 0),
    ];

    let ui_path = load_first(&mut fonts, "system_ui", ui_candidates);
    let mono_path = load_first(&mut fonts, "system_mono", mono_candidates);
    let mut cjk_key: Option<&str> = None;
    for (path, index) in cjk_candidates {
        if Some(*path) == ui_path {
            cjk_key = Some("system_ui");
            break;
        }
        if let Ok(bytes) = fs::read(path) {
            let mut data = egui::FontData::from_owned(bytes);
            data.index = *index;
            fonts.font_data.insert("system_cjk".to_string(), Arc::new(data));
            cjk_key = Some("system_cjk");
            break;
        }
    }
    let symbol_loaded = load_first(&mut fonts, "symbols", symbol_candidates).is_some();

    for (family, primary) in [
        (egui::FontFamily::Proportional, ui_path.map(|_| "system_ui")),
        (egui::FontFamily::Monospace, mono_path.map(|_| "system_mono")),
    ] {
        let mut families = fonts.families.remove(&family).unwrap_or_default();
        let mut ordered = Vec::new();
        if let Some(primary) = primary {
            ordered.push(primary.to_string());
        }
        if let Some(cjk) = cjk_key {
            if Some(cjk) != primary {
                ordered.push(cjk.to_string());
            }
        }
        if symbol_loaded {
            ordered.push("symbols".to_string());
        }
        ordered.append(&mut families);
        fonts.families.insert(family, ordered);
    }
    ctx.set_fonts(fonts);
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.process_translation_events(ctx);
        self.flush_debounced_actions(ctx);

        let pending_editor = self.sync.pending_editor.take();
        let pending_panel = self.sync.pending_panel.take();

        self.handle_shortcuts(ctx);
        self.handle_dropped_files(ctx);
        self.top_bar(ctx);
        self.settings_window(ctx);
        self.audit_window(ctx);
        self.file_dialog_window(ctx);
        self.confirm_window(ctx);

        if self.panel_visible {
            self.side_panel(ctx, pending_panel);
        } else {
            self.sync.last_panel = None;
            self.sync.pending_panel = None;
        }
        self.central_editor(ctx, pending_editor);
        self.status_bar(ctx);
        self.finish_scroll_sync(ctx, pending_editor, pending_panel);
        self.toast_overlay(ctx);
        self.handle_close_request(ctx);

        if let Some(at) = self.session_save_at {
            if Instant::now().duration_since(at) > Duration::from_millis(400) {
                self.session_save_at = None;
                self.save_session_now();
            }
        }
        if self.toast.is_some() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }
}

include!("app_ui.rs");
include!("app_dialogs.rs");
