use crate::scroll::{build_anchors, map_scroll_top};
use crate::theme;
use crate::storage::{
    self, AuditEntry, AuditLog, BlockCache, Config, SessionData, SessionState, UiState,
    WindowState,
};
use crate::translate::{
    BlockPhase, DEFAULT_SYSTEM_PROMPT, PlanBlock, STYLE_IDS, TARGET_LANGS, TranslateEvent,
    spawn_translation,
};
use eframe::egui::{
    self, Align, Align2, Color32, CornerRadius, FontId, Layout, Margin, Rect, RichText,
    ScrollArea, Sense, Stroke, TextEdit, Ui,
};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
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
            BlockUiState::Streaming => &self.translated,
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
    pub rev: u64,
    pub eol_crlf: bool,
    pub dirty: bool,
    pub scroll_offset: f32,
    pub cursor: usize,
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
    pub editor_blocks: Vec<(f32, f32)>,
    pub panel_blocks: Vec<(f32, f32)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SavePurpose {
    Normal,
    CloseTab,
    Quit,
}

pub enum NativeResult {
    Open(Vec<PathBuf>),
    Save(Option<PathBuf>),
}

pub enum DialogPending {
    Open,
    Save { tab_id: u64, purpose: SavePurpose },
}

pub struct NativeDialog {
    pub rx: Receiver<NativeResult>,
    pub pending: DialogPending,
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
    pub http_client: reqwest::blocking::Client,
    pub no_include_usage: Arc<Mutex<HashSet<String>>>,
    pub panel_visible: bool,
    pub panel_blocks: Vec<PanelBlock>,
    pub panel_message: String,
    pub translation: Option<ActiveTranslation>,
    pub retranslate_at: Option<Instant>,
    pub retranslate_force: bool,
    pub last_translated_content: String,
    pub sync: SyncState,
    pub frame_editor_offset: f32,
    pub frame_panel_offset: f32,
    pub editor_max: f32,
    pub panel_max: f32,
    pub editor_inner_top: f32,
    pub cursor_index: usize,
    pub caret_activity: f64,
    pub settings_open: bool,
    pub settings_draft: Config,
    pub settings_glossary: String,
    pub settings_system_buf: String,
    pub settings_focus_url: bool,
    pub pending_panel_enable: bool,
    pub key_draft: String,
    pub audit_open: bool,
    pub audit_entries: Vec<AuditEntry>,
    pub audit_selected: Option<usize>,
    pub clear_confirm: bool,
    pub menu_open: bool,
    pub native_dialog: Option<NativeDialog>,
    pub confirm: Option<ConfirmState>,
    pub pending_jump_line: Option<usize>,
    pub pending_focus_editor: bool,
    pub find_open: bool,
    pub find_query: String,
    pub find_focus: bool,
    pub find_jump: Option<i32>,
    pub find_current: usize,
    pub find_cache_tab: u64,
    pub find_cache_rev: u64,
    pub find_cache_query: String,
    pub find_cache_matches: Vec<(usize, usize)>,
    pub toast: Option<(String, Instant)>,
    pub lang: Lang,
    pub font_size: f32,
    pub wrap: bool,
    pub theme_pref: String,
    pub recent: Vec<String>,
    pub window_state: WindowState,
    pub session_save_at: Option<Instant>,
    pub closing: bool,
    pub allow_close: bool,
    pub close_queue: Vec<u64>,
    pub last_title: String,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        storage::ensure_migrated();
        setup_fonts(&cc.egui_ctx);
        crate::theme::install(&cc.egui_ctx);
        let mut config = storage::load_config();
        config.normalize();
        let api_key = storage::load_key();
        let cache = Arc::new(Mutex::new(BlockCache::load()));
        let audit = Arc::new(Mutex::new(AuditLog::new()));
        let http_client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new());
        let no_include_usage = Arc::new(Mutex::new(HashSet::new()));
        let saved = storage::load_session();
        let lang = match saved.ui.lang.as_deref() {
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
            http_client,
            no_include_usage,
            panel_visible: false,
            panel_blocks: Vec::new(),
            panel_message: String::new(),
            translation: None,
            retranslate_at: None,
            retranslate_force: false,
            last_translated_content: String::new(),
            sync: SyncState::default(),
            frame_editor_offset: 0.0,
            frame_panel_offset: 0.0,
            editor_max: 0.0,
            panel_max: 0.0,
            editor_inner_top: 0.0,
            cursor_index: 0,
            caret_activity: 0.0,
            settings_open: false,
            settings_glossary: String::new(),
            settings_system_buf: String::new(),
            settings_focus_url: false,
            pending_panel_enable: false,
            key_draft: String::new(),
            audit_open: false,
            audit_entries: Vec::new(),
            audit_selected: None,
            clear_confirm: false,
            menu_open: false,
            native_dialog: None,
            confirm: None,
            pending_jump_line: None,
            pending_focus_editor: false,
            find_open: false,
            find_query: String::new(),
            find_focus: false,
            find_jump: None,
            find_current: 0,
            find_cache_tab: 0,
            find_cache_rev: 0,
            find_cache_query: String::new(),
            find_cache_matches: Vec::new(),
            toast: None,
            lang,
            font_size: saved.ui.font_size.clamp(10.0, 30.0),
            wrap: saved.ui.wrap,
            theme_pref: saved.ui.theme.clone(),
            recent: saved.recent.clone(),
            window_state: saved.window.clone(),
            session_save_at: None,
            closing: false,
            allow_close: false,
            close_queue: Vec::new(),
            last_title: String::new(),
        };

        let mut opened: Vec<String> = saved.session.files.clone();
        let cli_args: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with('-')).collect();
        for arg in cli_args {
            if !opened.contains(&arg) {
                opened.push(arg);
            }
        }
        for file in opened {
            app.open_path_with_toast(Path::new(&file), false);
        }
        if app.tabs.is_empty() {
            app.new_tab();
        } else {
            let active = saved.session.active.min(app.tabs.len().saturating_sub(1));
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
            rev: 0,
            eol_crlf: false,
            dirty: false,
            scroll_offset: 0.0,
            cursor: 0,
        });
        self.activate_index(self.tabs.len() - 1, false);
    }

    pub fn clear_panel_state(&mut self) {
        self.cancel_translation();
        self.panel_blocks.clear();
        self.panel_message.clear();
        self.last_translated_content.clear();
        self.retranslate_at = None;
        self.retranslate_force = false;
        self.sync.panel_blocks.clear();
        self.sync.editor_blocks.clear();
        self.sync.last_panel = None;
        self.sync.pending_panel = None;
    }

    pub fn activate_index(&mut self, index: usize, retranslate: bool) {
        if index >= self.tabs.len() {
            return;
        }
        if let Some(prev) = self.tabs.get_mut(self.active) {
            prev.scroll_offset = self.frame_editor_offset;
            prev.cursor = self.cursor_index;
        }
        let changed = self.active != index;
        self.active = index;
        let (target_scroll, target_cursor) = {
            let tab = &self.tabs[index];
            (tab.scroll_offset, tab.cursor)
        };
        self.sync.pending_editor = Some(target_scroll);
        self.sync.last_editor = None;
        self.sync.last_panel = None;
        self.sync.need_align_panel = true;
        self.cursor_index = target_cursor;
        self.pending_focus_editor = true;
        self.mark_session_changed();
        if changed || retranslate {
            self.clear_panel_state();
            if self.panel_visible {
                self.retranslate_force = true;
                self.retranslate_at = Some(Instant::now() + Duration::from_millis(60));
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

    pub fn add_recent(&mut self, path: &Path) {
        let text = path.to_string_lossy().to_string();
        self.recent.retain(|item| item != &text);
        self.recent.insert(0, text);
        self.recent.truncate(10);
        self.mark_session_changed();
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
        let stored = path.to_path_buf();
        let id = self.next_tab_id;
        self.next_tab_id += 1;
        self.tabs.push(Tab {
            id,
            path: Some(stored.clone()),
            name: file.name,
            content: file.content,
            rev: 0,
            eol_crlf: file.crlf,
            dirty: false,
            scroll_offset: 0.0,
            cursor: 0,
        });
        if activate {
            self.activate_index(self.tabs.len() - 1, false);
        }
        self.add_recent(&stored);
        self.mark_session_changed();
        Ok(())
    }

    pub fn open_path_with_toast(&mut self, path: &Path, activate: bool) {
        if let Err(err) = self.open_path(path, activate) {
            self.toast_error_for(err, path);
        }
    }

    pub fn save_tab(&mut self, index: usize, force_dialog: bool) {
        self.request_save(index, force_dialog, SavePurpose::Normal);
    }

    pub fn request_save(&mut self, index: usize, force_dialog: bool, purpose: SavePurpose) {
        let Some(tab) = self.tabs.get(index) else { return };
        let needs_dialog = force_dialog || tab.path.is_none();
        let tab_id = tab.id;
        if needs_dialog {
            if self.native_dialog.is_some() {
                if purpose == SavePurpose::Quit {
                    self.abort_quit();
                }
                return;
            }
            let suggested = tab
                .path
                .as_ref()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| {
                    let lower = tab.name.to_lowercase();
                    if lower.ends_with(".txt") {
                        tab.name.clone()
                    } else {
                        format!("{}.txt", tab.name)
                    }
                });
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let path = PathBuf::from(&suggested);
                let mut dialog = rfd::FileDialog::new()
                    .add_filter("Markdown", &["md"])
                    .add_filter("Text", &["txt"])
                    .add_filter("All files", &["*"]);
                if let Some(parent) = path.parent() {
                    if !parent.as_os_str().is_empty() {
                        dialog = dialog.set_directory(parent);
                    }
                }
                if let Some(name) = path.file_name() {
                    dialog = dialog.set_file_name(name.to_string_lossy().to_string());
                }
                let chosen = dialog.save_file();
                let _ = tx.send(NativeResult::Save(chosen));
            });
            self.native_dialog = Some(NativeDialog {
                rx,
                pending: DialogPending::Save { tab_id, purpose },
            });
            return;
        }
        let ok = self.write_tab(index);
        if ok {
            match purpose {
                SavePurpose::CloseTab => self.close_tab_now(tab_id),
                SavePurpose::Quit => {}
                SavePurpose::Normal => {}
            }
        } else if purpose == SavePurpose::Quit {
            self.abort_quit();
        }
    }

    pub fn write_tab(&mut self, index: usize) -> bool {
        let Some(tab) = self.tabs.get(index) else { return false };
        let Some(path) = tab.path.clone() else { return false };
        match write_text_file(&path, &tab.content, tab.eol_crlf) {
            Ok(()) => {
                if let Some(tab) = self.tabs.get_mut(index) {
                    tab.dirty = false;
                    tab.name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| tab.name.clone());
                }
                self.add_recent(&path);
                self.mark_session_changed();
                true
            }
            Err(err) => {
                self.show_toast(format!("{}: {err}", self.t("保存失败", "Could not save")));
                false
            }
        }
    }

    pub fn close_tab_request(&mut self, id: u64) {
        if self.closing || self.confirm.is_some() {
            return;
        }
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else { return };
        if self.tabs[index].dirty {
            let name = self.tabs[index].name.clone();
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
        let was_active = self.tabs[index].id == self.tabs.get(self.active).map(|t| t.id).unwrap_or(0);
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.clear_panel_state();
            self.new_tab();
            return;
        }
        if was_active {
            let next = index.min(self.tabs.len() - 1);
            // The old active index now points at the next tab; clear it so
            // activate_index does not overwrite that tab's cursor/scroll with
            // the closed tab's state.
            self.active = usize::MAX;
            self.activate_index(next, true);
            if self.panel_visible {
                self.retranslate_force = true;
                self.retranslate_at = Some(Instant::now());
            }
        } else if index < self.active {
            self.active -= 1;
            self.mark_session_changed();
        } else {
            self.mark_session_changed();
        }
    }

    pub fn show_toast(&mut self, text: String) {
        self.toast = Some((text, Instant::now()));
    }

    pub fn mark_session_changed(&mut self) {
        self.session_save_at = Some(Instant::now());
    }

    pub fn save_session_now(&mut self) {
        let file_tabs: Vec<&Tab> = self.tabs.iter().filter(|tab| tab.path.is_some()).collect();
        let active_path = self.active_tab().and_then(|tab| tab.path.as_ref());
        let active = active_path
            .and_then(|path| file_tabs.iter().position(|tab| tab.path.as_ref() == Some(path)))
            .unwrap_or(0);
        let state = SessionState {
            recent: self.recent.clone(),
            session: SessionData {
                files: file_tabs
                    .iter()
                    .filter_map(|tab| tab.path.as_ref().map(|p| p.to_string_lossy().to_string()))
                    .collect(),
                active,
            },
            window: self.window_state.clone(),
            ui: UiState {
                lang: Some(if self.lang == Lang::Zh { "zh-CN".into() } else { "en".into() }),
                wrap: self.wrap,
                font_size: self.font_size,
                theme: self.theme_pref.clone(),
            },
        };
        storage::save_session(&state);
    }

    pub fn start_translation(&mut self) {
        if !self.panel_visible {
            return;
        }
        if self.api_key.trim().is_empty() {
            self.pending_panel_enable = true;
            self.open_settings();
            return;
        }
        let Some(tab) = self.active_tab() else { return };
        let text = tab.content.clone();
        if self.translation.as_ref().is_some_and(|t| {
            t.doc_id > 0 && !t.cancel.load(Ordering::SeqCst)
        }) {
            let _ = self.translation.as_ref().map(|t| t.cancel.store(true, Ordering::SeqCst));
        }
        self.translation = None;
        self.last_translated_content = text.clone();
        self.retranslate_at = None;
        self.retranslate_force = false;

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
            self.http_client.clone(),
            Arc::clone(&self.cache),
            Arc::clone(&self.audit),
            Arc::clone(&self.no_include_usage),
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
            self.pending_panel_enable = false;
            self.cancel_translation();
            return;
        }
        self.sync.need_align_panel = true;
        if self.api_key.trim().is_empty() {
            self.pending_panel_enable = true;
            self.open_settings();
            return;
        }
        self.start_translation();
    }

    pub fn open_settings(&mut self) {
        if self.settings_open {
            return;
        }
        self.settings_draft = self.config.clone();
        self.settings_glossary = self
            .config
            .glossary
            .iter()
            .map(|e| format!("{} => {}", e.from, e.to))
            .collect::<Vec<_>>()
            .join("\n");
        self.settings_system_buf = if self.config.system_prompt.trim().is_empty() {
            DEFAULT_SYSTEM_PROMPT.to_string()
        } else {
            self.config.system_prompt.clone()
        };
        self.key_draft.clear();
        self.settings_focus_url = true;
        self.settings_open = true;
    }

    pub fn cancel_settings(&mut self) {
        self.settings_open = false;
        if self.pending_panel_enable {
            self.pending_panel_enable = false;
            if self.api_key.trim().is_empty() {
                self.panel_visible = false;
                self.cancel_translation();
                self.show_toast(
                    self.t("先配置模型接口和 API Key", "Configure the model endpoint and API key first")
                        .to_string(),
                );
            }
        }
    }

    pub fn on_settings_saved(&mut self) {
        self.settings_open = false;
        let pending = self.pending_panel_enable;
        self.pending_panel_enable = false;
        if pending && self.panel_visible {
            if self.api_key.trim().is_empty() {
                self.panel_visible = false;
                self.cancel_translation();
                self.show_toast(
                    self.t("先配置模型接口和 API Key", "Configure the model endpoint and API key first")
                        .to_string(),
                );
                return;
            }
            self.start_translation();
            return;
        }
        if self.panel_visible {
            self.start_translation();
        }
    }

    pub fn launch_open_dialog(&mut self) {
        if self.native_dialog.is_some() {
            return;
        }
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            let files = rfd::FileDialog::new()
                .add_filter("Text", &["md", "markdown", "txt", "log", "json", "yml", "yaml"])
                .add_filter("All files", &["*"])
                .pick_files()
                .unwrap_or_default();
            let _ = tx.send(NativeResult::Open(files));
        });
        self.native_dialog = Some(NativeDialog { rx, pending: DialogPending::Open });
    }

    pub fn poll_native_dialog(&mut self, ctx: &egui::Context) {
        let Some(dialog) = &self.native_dialog else { return };
        let result = match dialog.rx.try_recv() {
            Ok(result) => Some(result),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                ctx.request_repaint_after(Duration::from_millis(50));
                None
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                match dialog.pending {
                    DialogPending::Open => Some(NativeResult::Open(Vec::new())),
                    DialogPending::Save { .. } => Some(NativeResult::Save(None)),
                }
            }
        };
        let Some(result) = result else { return };
        let pending = self.native_dialog.take().unwrap().pending;
        match (pending, result) {
            (DialogPending::Open, NativeResult::Open(paths)) => {
                for path in paths {
                    self.open_path_with_toast(&path, true);
                }
            }
            (DialogPending::Save { tab_id, purpose }, NativeResult::Save(choice)) => {
                let Some(choice) = choice else {
                    if purpose == SavePurpose::Quit {
                        self.abort_quit();
                    }
                    return;
                };
                let Some(index) = self.tabs.iter().position(|tab| tab.id == tab_id) else {
                    if purpose == SavePurpose::Quit {
                        self.abort_quit();
                    }
                    return;
                };
                // Match the original JS: path/name are updated before the write.
                if let Some(tab) = self.tabs.get_mut(index) {
                    tab.path = Some(choice.clone());
                    tab.name = choice
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_else(|| tab.name.clone());
                }
                if self.write_tab(index) {
                    match purpose {
                        SavePurpose::Normal => {}
                        SavePurpose::CloseTab => self.close_tab_now(tab_id),
                        SavePurpose::Quit => self.advance_quit(ctx),
                    }
                } else if purpose == SavePurpose::Quit {
                    self.abort_quit();
                }
            }
            _ => {}
        }
    }

    pub fn advance_quit(&mut self, ctx: &egui::Context) {
        while let Some(next_id) = self.close_queue.first().copied() {
            self.close_queue.remove(0);
            let Some(index) = self.tabs.iter().position(|tab| tab.id == next_id) else { continue };
            if !self.tabs[index].dirty {
                continue;
            }
            if self.active != index {
                self.activate_index(index, false);
            }
            let name = self.tabs[index].name.clone();
            self.confirm = Some(ConfirmState {
                tab_id: Some(next_id),
                name,
                action: PendingClose::Quit,
            });
            return;
        }
        self.finish_quit(ctx);
    }

    pub fn finish_quit(&mut self, ctx: &egui::Context) {
        self.confirm = None;
        self.save_session_now();
        self.session_save_at = None;
        self.closing = true;
        self.allow_close = true;
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    pub fn abort_quit(&mut self) {
        self.closing = false;
        self.allow_close = false;
        self.close_queue.clear();
        self.confirm = None;
    }

    pub fn process_translation_events(&mut self, ctx: &egui::Context) {
        let active_doc_id = self.translation.as_ref().map(|t| t.doc_id);
        let mut events: Vec<TranslateEvent> = Vec::new();
        let mut finished = false;
        if let Some(active) = &self.translation {
            loop {
                match active.rx.try_recv() {
                    Ok(event) => {
                        if matches!(event, TranslateEvent::Complete { doc_id, .. } if Some(doc_id) == active_doc_id) {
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
                TranslateEvent::Plan { doc_id, blocks, total: _ } => {
                    if Some(doc_id) != active_doc_id {
                        continue;
                    }
                    self.apply_plan(blocks);
                    self.sync.need_align_panel = true;
                }
                TranslateEvent::Block { doc_id, id, phase, text, code: _ } => {
                    if Some(doc_id) != active_doc_id {
                        continue;
                    }
                    let Some(block) = self.panel_blocks.iter_mut().find(|b| b.id == id) else { continue };
                    match phase {
                        BlockPhase::Start => {
                            block.state = BlockUiState::Streaming;
                            block.translated.clear();
                            self.sync.need_align_panel = true;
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
                TranslateEvent::Delta { doc_id, id, text } => {
                    if Some(doc_id) != active_doc_id {
                        continue;
                    }
                    if let Some(block) = self.panel_blocks.iter_mut().find(|b| b.id == id) {
                        block.translated.push_str(&text);
                        block.state = BlockUiState::Streaming;
                        self.sync.need_align_panel = true;
                    }
                }
                TranslateEvent::Complete { doc_id, cancelled: _, errors } => {
                    if Some(doc_id) != active_doc_id {
                        continue;
                    }
                    if errors > 0 {
                        let msg = format!(
                            "{} {}",
                            errors,
                            self.t("段翻译失败，见 AI 审计", "blocks failed — see AI Audit")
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
            if self.translation.is_some() {
                ctx.request_repaint_after(Duration::from_millis(50));
            }
            if let Some(at) = self.retranslate_at {
                let now = Instant::now();
                if now >= at {
                    let current = self.active_tab().map(|t| t.content.clone()).unwrap_or_default();
                    if self.retranslate_force || current != self.last_translated_content {
                        self.start_translation();
                    } else {
                        self.retranslate_at = None;
                    }
                } else {
                    ctx.request_repaint_after(at.duration_since(now));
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
    let mut content = String::from_utf8(bytes).map_err(|_| "ENCODING".to_string())?;
    if content.starts_with('\u{feff}') {
        content.remove(0);
    }
    let crlf = content.contains("\r\n");
    let content = if crlf { content.replace("\r\n", "\n") } else { content };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    Ok(FilePayload { name, content, crlf })
}

fn write_text_file(path: &Path, content: &str, crlf: bool) -> std::io::Result<()> {
    let output = if crlf { content.replace('\n', "\r\n") } else { content.to_string() };
    storage::write_file_atomic(path, output.as_bytes(), false)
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

fn viewport_window_state(ctx: &egui::Context, prev: &WindowState) -> WindowState {
    let info = ctx.input(|i| i.viewport().clone());
    let maximized = info.maximized.unwrap_or(false);
    let mut next = prev.clone();
    next.maximized = maximized;
    if !maximized {
        if let Some(inner) = info.inner_rect {
            next.width = inner.width().max(1.0);
            next.height = inner.height().max(1.0);
        }
        if let Some(outer) = info.outer_rect {
            next.x = Some(outer.left());
            next.y = Some(outer.top());
        }
    }
    next
}

impl eframe::App for App {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let prev_window = self.window_state.clone();
        self.window_state = viewport_window_state(ctx, &self.window_state);
        if self.window_state != prev_window {
            self.mark_session_changed();
        }
        self.process_translation_events(ctx);
        self.poll_native_dialog(ctx);
        self.flush_debounced_actions(ctx);

        let pending_editor = self.sync.pending_editor.take();
        let pending_panel = self.sync.pending_panel.take();

        self.handle_shortcuts(ctx);
        self.handle_dropped_files(ctx);
        self.handle_window_resize(ctx);
        self.window_background(ctx);
        self.top_bar(ctx);
        self.settings_window(ctx);
        self.audit_window(ctx);
        self.confirm_window(ctx);

        // Status bar is a full-width bottom panel: install it before the
        // side panel so it is not narrowed to the editor column.
        self.status_bar(ctx);
        if self.panel_visible {
            self.side_panel(ctx, pending_panel);
        } else {
            self.sync.last_panel = None;
            self.sync.pending_panel = None;
        }
        self.central_editor(ctx, pending_editor);
        self.finish_scroll_sync(ctx, pending_editor, pending_panel);
        self.window_border(ctx);
        self.toast_overlay(ctx);
        self.handle_close_request(ctx);

        // Dynamic window title: "{name}{dirty dot} — Yiji".
        let title = match self.active_tab() {
            Some(tab) => format!("{}{} — Yiji", tab.name, if tab.dirty { " ●" } else { "" }),
            None => "Yiji".to_string(),
        };
        if title != self.last_title {
            self.last_title = title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }

        if let Some(at) = self.session_save_at {
            let elapsed = Instant::now().duration_since(at);
            if elapsed > Duration::from_millis(400) {
                self.session_save_at = None;
                self.save_session_now();
            } else {
                ctx.request_repaint_after(Duration::from_millis(400).saturating_sub(elapsed));
            }
        }
        if let Some((_, at)) = &self.toast {
            let remaining = Duration::from_millis(3200)
                .saturating_sub(at.elapsed())
                .max(Duration::from_millis(16));
            ctx.request_repaint_after(remaining);
        }
    }
}

include!("app_ui.rs");
include!("app_dialogs.rs");

#[cfg(test)]
mod parity_tests {
    use super::*;

    #[test]
    fn crlf_normalization_only_touches_crlf_pairs() {
        let dir = std::env::temp_dir().join(format!("yiji-cr-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let lf = dir.join("lf.txt");
        fs::write(&lf, b"a\rb\r\nc").unwrap();
        let file = read_text_file(&lf).unwrap();
        assert_eq!(file.content, "a\rb\nc");
        assert!(file.crlf);
        write_text_file(&lf, &file.content, true).unwrap();
        assert_eq!(fs::read(&lf).unwrap(), b"a\rb\r\nc");

        let plain = dir.join("plain.txt");
        fs::write(&plain, b"line1\nline2").unwrap();
        let file = read_text_file(&plain).unwrap();
        assert!(!file.crlf);
        assert_eq!(file.content, "line1\nline2");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_text_file_rejects_invalid_utf8() {
        let dir = std::env::temp_dir().join(format!("yiji-utf8-test-{}", std::process::id()));
        let _ = fs::create_dir_all(&dir);
        let invalid = dir.join("gbk.txt");
        fs::write(&invalid, &[0xc4, 0xe3, 0xba, 0xc3]).unwrap();
        let err = read_text_file(&invalid).err();
        assert_eq!(err.as_deref(), Some("ENCODING"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn find_matches_is_case_insensitive_and_skips_utf8_safely() {
        let text = "Hello 世界 hello HELLO";
        let matches = find_matches(text, "hello");
        assert_eq!(matches.len(), 3);
        assert_eq!(&text[matches[0].0..matches[0].1], "Hello");
        assert_eq!(&text[matches[1].0..matches[1].1], "hello");
        assert_eq!(&text[matches[2].0..matches[2].1], "HELLO");
        assert!(find_matches(text, "不存在").is_empty());
        assert!(find_matches(text, "").is_empty());

        let non_overlapping = "aaaa";
        assert_eq!(find_matches(non_overlapping, "aa"), vec![(0, 2), (2, 4)]);

        let unicode = "Über über 世世界";
        let u_matches = find_matches(unicode, "über");
        assert_eq!(u_matches.len(), 2);
        assert_eq!(&unicode[u_matches[0].0..u_matches[0].1], "Über");
        assert_eq!(&unicode[u_matches[1].0..u_matches[1].1], "über");
        let cjk = find_matches(unicode, "世界");
        assert_eq!(cjk.len(), 1);
        assert_eq!(&unicode[cjk[0].0..cjk[0].1], "世界");

        let expanded = "İİ";
        let expanded_matches = find_matches(expanded, "İ");
        assert_eq!(expanded_matches, vec![(0, 2), (2, 4)]);
        assert!(find_matches("İ", "i").is_empty());
        assert_eq!(find_matches("Kelvin", "k"), vec![(0, 3)]);
    }

    #[test]
    fn line_start_char_handles_first_and_later_lines() {
        let text = "one\ntwo\nthree";
        assert_eq!(line_start_char(text, 1), 0);
        assert_eq!(line_start_char(text, 2), 4);
        assert_eq!(line_start_char(text, 3), 8);
    }

    #[test]
    fn ime_area_covers_caret_row_and_is_never_zero_width() {
        let row = Rect::from_min_max(egui::pos2(62.4, 145.0), egui::pos2(62.4, 172.0));
        let windows = ime_area_rect(row, 1080.0, true);
        assert_eq!(windows.left(), 62.4);
        assert_eq!(windows.top(), 145.0);
        assert_eq!(windows.bottom(), 172.0);
        assert!(windows.width() > 1000.0);
        let other = ime_area_rect(row, 1080.0, false);
        assert_eq!(other.width(), 2.0);
        assert_eq!(other.height(), 27.0);
    }

    #[test]
    fn caret_height_uses_baseline_and_font_metrics() {
        let row = Rect::from_min_max(egui::pos2(62.4, 145.0), egui::pos2(62.4, 172.0));
        // baseline relative to the galley (glyph.pos.y), font ascent, font height
        let (top, bottom) = caret_span(row, 117.0, Some((18.0, 17.40625, 21.71875)));
        let baseline = 117.0 + 18.0;
        assert!((top - (baseline - 17.40625)).abs() < 0.001);
        assert!((bottom - (baseline + 4.3125)).abs() < 0.001);
        assert!((bottom - top - 21.71875).abs() < 0.001);
        // Fallback for an empty row: full row height centered.
        let (top, bottom) = caret_span(row, 117.0, None);
        assert_eq!(top, 145.0);
        assert_eq!(bottom, 172.0);
    }
}
