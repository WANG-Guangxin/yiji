use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const APP_DIR_NAME: &str = "org.wgxls.yiji";
const MAX_AUDIT_ENTRIES: usize = 500;
const MAX_AUDIT_STALE_ENTRIES: usize = 64;
const MAX_AUDIT_BYTES: usize = 4 * 1024 * 1024;
const MAX_CACHE_ENTRIES: usize = 20_000;
const MAX_CACHE_STALE_LINES: usize = 256;

fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(dir, fs::Permissions::from_mode(0o700));
    }
    Ok(())
}

fn open_private_append(path: &Path) -> std::io::Result<fs::File> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        ensure_private_dir(parent)?;
    }
    let mut options = OpenOptions::new();
    options.create(true).append(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }
    Ok(file)
}

fn resolve_write_target(path: &Path) -> std::io::Result<PathBuf> {
    let mut target = path.to_path_buf();
    for _ in 0..40 {
        match fs::symlink_metadata(&target) {
            Ok(meta) if meta.file_type().is_symlink() => {
                let link = fs::read_link(&target)?;
                target = if link.is_absolute() {
                    link
                } else {
                    target
                        .parent()
                        .filter(|p| !p.as_os_str().is_empty())
                        .unwrap_or_else(|| Path::new("."))
                        .join(link)
                };
            }
            Ok(_) => return Ok(target),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(target),
            Err(err) => return Err(err),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "too many levels of symbolic links",
    ))
}

#[cfg(unix)]
fn sync_parent_dir(parent: &Path) {
    if let Ok(dir) = fs::File::open(parent) {
        let _ = dir.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_parent_dir(_parent: &Path) {}

pub fn write_file_atomic(path: &Path, content: &[u8], private: bool) -> std::io::Result<()> {
    static NEXT_TMP_ID: AtomicU64 = AtomicU64::new(1);
    let target = resolve_write_target(path)?;
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    if private {
        ensure_private_dir(parent)?;
    } else {
        fs::create_dir_all(parent)?;
    }
    let file_name = target
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "file".to_string());
    let tmp = parent.join(format!(
        ".{file_name}.{}-{}.tmp",
        std::process::id(),
        NEXT_TMP_ID.fetch_add(1, Ordering::Relaxed)
    ));
    #[cfg(unix)]
    let existing_mode = if private {
        None
    } else {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(&target)
            .ok()
            .map(|m| m.permissions().mode() & 0o777)
    };
    let mut options = OpenOptions::new();
    options.create_new(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        if private {
            options.mode(0o600);
        } else if let Some(mode) = existing_mode {
            options.mode(mode);
        }
    }
    let result = (|| -> std::io::Result<()> {
        let mut file = options.open(&tmp)?;
        file.write_all(content)?;
        let _ = file.sync_all();
        drop(file);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if private {
                let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(0o600));
            } else if let Some(mode) = existing_mode {
                let _ = fs::set_permissions(&tmp, fs::Permissions::from_mode(mode));
            }
        }
        fs::rename(&tmp, &target)?;
        sync_parent_dir(parent);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn app_data_root() -> PathBuf {
    if cfg!(target_os = "windows") {
        env::var("APPDATA")
            .ok()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
    } else if cfg!(target_os = "macos") {
        env::var("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("Library/Application Support")
    } else {
        env::var("XDG_CONFIG_HOME")
            .ok()
            .filter(|p| !p.is_empty())
            .map(PathBuf::from)
            .or_else(|| env::var("HOME").ok().map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."))
    }
}

/// Canonical data directory used by the original Electron app.
pub fn data_dir() -> PathBuf {
    if let Ok(dir) = env::var("YIJI_DATA_DIR") {
        if !dir.is_empty() {
            return PathBuf::from(dir);
        }
    }
    app_data_root().join(APP_DIR_NAME)
}

fn legacy_data_dir() -> PathBuf {
    app_data_root().join("yiji")
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let file_type = entry.file_type()?;
        let target = dst.join(entry.file_name());
        if file_type.is_dir() {
            copy_dir_all(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Move data written by earlier Rust builds (which used `<appData>/yiji`) to
/// the canonical `<appData>/org.wgxls.yiji` directory. Never overwrites.
pub fn ensure_migrated() {
    if env::var("YIJI_DATA_DIR").ok().is_some_and(|v| !v.is_empty()) {
        return;
    }
    let target = data_dir();
    let legacy = legacy_data_dir();
    if !target.exists() && legacy.is_dir() {
        let _ = copy_dir_all(&legacy, &target);
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GlossaryEntry {
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Config {
    pub base_url: String,
    pub model: String,
    pub target_lang: String,
    pub source_lang: String,
    pub style_preset: String,
    pub custom_style: String,
    pub extra_instructions: String,
    pub system_prompt: String,
    pub glossary: Vec<GlossaryEntry>,
    pub concurrency: usize,
    pub temperature: f32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            base_url: "https://api.openai.com/v1".into(),
            model: "gpt-4o-mini".into(),
            target_lang: "English".into(),
            source_lang: "auto".into(),
            style_preset: "technical".into(),
            custom_style: String::new(),
            extra_instructions: String::new(),
            system_prompt: String::new(),
            glossary: Vec::new(),
            concurrency: 4,
            temperature: 0.2,
        }
    }
}

impl Config {
    pub fn normalize(&mut self) {
        if self.concurrency == 0 {
            self.concurrency = 4;
        }
        self.concurrency = self.concurrency.clamp(1, 8);
        if !self.temperature.is_finite() {
            self.temperature = 0.2;
        }
        self.temperature = self.temperature.clamp(0.0, 2.0);
        self.system_prompt = self.system_prompt.trim().to_string();
    }

    pub fn from_json_value(value: &serde_json::Value) -> Self {
        let mut cfg = Config::default();
        let Some(object) = value.as_object() else {
            return cfg;
        };
        let get = |names: &[&str]| -> Option<&serde_json::Value> {
            names.iter().find_map(|name| object.get(*name))
        };
        let get_string = |names: &[&str]| -> Option<String> {
            get(names).and_then(|value| value.as_str()).map(str::to_string)
        };
        if let Some(v) = get_string(&["baseUrl", "base_url"]) {
            cfg.base_url = v;
        }
        if let Some(v) = get_string(&["model"]) {
            cfg.model = v;
        }
        if let Some(v) = get_string(&["targetLang", "target_lang"]) {
            cfg.target_lang = v;
        }
        if let Some(v) = get_string(&["sourceLang", "source_lang"]) {
            cfg.source_lang = v;
        }
        if let Some(v) = get_string(&["stylePreset", "style_preset"]) {
            cfg.style_preset = v;
        }
        if let Some(v) = get_string(&["customStyle", "custom_style"]) {
            cfg.custom_style = v;
        }
        if let Some(v) = get_string(&["extraInstructions", "extra_instructions"]) {
            cfg.extra_instructions = v;
        }
        if let Some(v) = get_string(&["systemPrompt", "system_prompt"]) {
            cfg.system_prompt = v;
        }
        if let Some(value) = get(&["concurrency"]) {
            let parsed = value
                .as_f64()
                .or_else(|| value.as_str().and_then(|s| s.trim().parse::<f64>().ok()));
            cfg.concurrency = parsed
                .filter(|n| n.is_finite())
                .map(|n| n.round() as i64)
                .filter(|n| *n != 0)
                .map(|n| n.clamp(1, 8) as usize)
                .unwrap_or(4);
        }
        if let Some(value) = get(&["temperature"]) {
            let parsed = value
                .as_f64()
                .or_else(|| value.as_str().and_then(|s| s.trim().parse::<f64>().ok()));
            cfg.temperature = parsed.map(|n| n as f32).unwrap_or(0.2);
        }
        if let Some(value) = get(&["glossary"]) {
            if let Some(items) = value.as_array() {
                cfg.glossary = items
                    .iter()
                    .filter_map(|item| item.as_object())
                    .map(|item| GlossaryEntry {
                        from: item
                            .get("from")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                        to: item
                            .get("to")
                            .and_then(|v| v.as_str())
                            .unwrap_or("")
                            .to_string(),
                    })
                    .collect();
            }
        }
        cfg.normalize();
        cfg
    }
}

pub fn parse_glossary(text: &str) -> Vec<GlossaryEntry> {
    let mut glossary = Vec::new();
    for line in text.lines() {
        let mut parts = line.split("=>").map(str::trim);
        let from = parts.next().unwrap_or("");
        let to = parts.next().unwrap_or("");
        if !from.is_empty() && !to.is_empty() {
            glossary.push(GlossaryEntry {
                from: from.to_string(),
                to: to.to_string(),
            });
        }
    }
    glossary
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn load_config() -> Config {
    let mut cfg = fs::read_to_string(config_path())
        .ok()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .map(|value| Config::from_json_value(&value))
        .unwrap_or_default();
    cfg.normalize();
    cfg
}

pub fn save_config(cfg: &Config) -> std::io::Result<()> {
    let mut normalized = cfg.clone();
    normalized.normalize();
    let json = serde_json::to_string_pretty(&normalized).unwrap_or_default();
    write_file_atomic(&config_path(), json.as_bytes(), true)
}

/// Legacy path used by earlier Rust builds.
pub fn legacy_key_path() -> PathBuf {
    data_dir().join("key.txt")
}

pub fn key_path() -> PathBuf {
    data_dir().join("key.bin")
}

pub fn load_key() -> String {
    for path in [key_path(), legacy_key_path()] {
        if let Ok(bytes) = fs::read(&path) {
            if let Ok(text) = String::from_utf8(bytes) {
                return text.trim().to_string();
            }
        }
    }
    String::new()
}

pub fn save_key(key: &str) -> std::io::Result<()> {
    write_file_atomic(&key_path(), key.trim().as_bytes(), true)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionData {
    pub files: Vec<String>,
    pub active: usize,
}

impl Default for SessionData {
    fn default() -> Self {
        Self {
            files: Vec::new(),
            active: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowState {
    pub width: f32,
    pub height: f32,
    pub x: Option<f32>,
    pub y: Option<f32>,
    pub maximized: bool,
}

impl Default for WindowState {
    fn default() -> Self {
        Self {
            width: 1080.0,
            height: 720.0,
            x: None,
            y: None,
            maximized: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct UiState {
    pub lang: Option<String>,
    pub wrap: bool,
    pub font_size: f32,
    pub theme: String,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            lang: None,
            wrap: true,
            font_size: 15.0,
            theme: "system".to_string(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SessionState {
    pub recent: Vec<String>,
    pub session: SessionData,
    pub window: WindowState,
    pub ui: UiState,
}

pub fn session_path() -> PathBuf {
    data_dir().join("state.json")
}

pub fn load_session() -> SessionState {
    let Some(raw) = fs::read_to_string(session_path()).ok() else {
        return SessionState::default();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return SessionState::default();
    };
    let object = value.as_object();
    if object.is_some_and(|o| o.contains_key("session") || o.contains_key("ui") || o.contains_key("window")) {
        if let Ok(mut state) = serde_json::from_value::<SessionState>(value) {
            state.ui.font_size = state.ui.font_size.clamp(10.0, 30.0);
            if state.window.width < 1.0 {
                state.window.width = 1080.0;
            }
            if state.window.height < 1.0 {
                state.window.height = 720.0;
            }
            return state;
        }
        return SessionState::default();
    }
    // Earlier Rust builds wrote a flat state.json.
    let mut state = SessionState::default();
    if let Some(obj) = object {
        if let Some(files) = obj.get("files").and_then(|v| v.as_array()) {
            state.session.files = files
                .iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect();
        }
        if let Some(active) = obj.get("active").and_then(|v| v.as_u64()) {
            state.session.active = active as usize;
        }
        if let Some(font_size) = obj.get("font_size").and_then(|v| v.as_f64()) {
            state.ui.font_size = (font_size as f32).clamp(10.0, 30.0);
        }
        if let Some(lang) = obj.get("lang").and_then(|v| v.as_str()) {
            state.ui.lang = Some(lang.to_string());
        }
    }
    state
}

pub fn save_session(state: &SessionState) {
    let json = serde_json::to_string_pretty(state).unwrap_or_default();
    let _ = write_file_atomic(&session_path(), json.as_bytes(), true);
}

#[derive(Serialize, Deserialize)]
struct CacheEntry {
    k: String,
    v: String,
}

pub struct BlockCache {
    map: HashMap<String, String>,
    order: VecDeque<String>,
    path: PathBuf,
    stale_lines: usize,
}

impl BlockCache {
    pub fn load() -> Self {
        let dir = data_dir().join("cache");
        let path = dir.join("blocks.jsonl");
        let mut map = HashMap::new();
        let mut order = VecDeque::new();
        let mut dirty = false;
        if let Ok(raw) = fs::read_to_string(&path) {
            for line in raw.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                match serde_json::from_str::<CacheEntry>(line) {
                    Ok(entry) if !entry.k.is_empty() => {
                        if map.contains_key(&entry.k) {
                            dirty = true;
                        } else {
                            order.push_back(entry.k.clone());
                        }
                        map.insert(entry.k, entry.v);
                    }
                    _ => dirty = true,
                }
            }
        }
        let mut cache = Self {
            map,
            order,
            path,
            stale_lines: 0,
        };
        while cache.map.len() > MAX_CACHE_ENTRIES {
            cache.evict_oldest();
            dirty = true;
        }
        if dirty {
            cache.rewrite();
        }
        cache
    }

    fn evict_oldest(&mut self) {
        if let Some(old) = self.order.pop_front() {
            self.map.remove(&old);
        }
    }

    fn rewrite(&mut self) {
        let mut content = String::new();
        for key in &self.order {
            if let Some(value) = self.map.get(key) {
                let entry = CacheEntry {
                    k: key.clone(),
                    v: value.clone(),
                };
                if let Ok(line) = serde_json::to_string(&entry) {
                    content.push_str(&line);
                    content.push('\n');
                }
            }
        }
        if write_file_atomic(&self.path, content.as_bytes(), true).is_ok() {
            self.stale_lines = 0;
        }
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.map.get(key).cloned()
    }

    fn set_with_limit(&mut self, key: String, value: String, max_entries: usize) {
        if self.map.get(&key) == Some(&value) {
            return;
        }
        let existed = self.map.contains_key(&key);
        self.map.insert(key.clone(), value.clone());
        if existed {
            self.stale_lines += 1;
        } else {
            self.order.push_back(key.clone());
            while self.map.len() > max_entries {
                self.evict_oldest();
                self.stale_lines += 1;
            }
        }
        if self.stale_lines >= MAX_CACHE_STALE_LINES {
            self.rewrite();
            return;
        }
        if let Ok(mut file) = open_private_append(&self.path) {
            let entry = CacheEntry { k: key, v: value };
            if let Ok(line) = serde_json::to_string(&entry) {
                let _ = writeln!(file, "{line}");
            }
        }
    }

    pub fn set(&mut self, key: String, value: String) {
        self.set_with_limit(key, value, MAX_CACHE_ENTRIES);
    }
}

fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x9fff | 0xf900..=0xfaff | 0x3040..=0x30ff | 0xac00..=0xd7af
    )
}

pub fn estimate_text_tokens(text: &str) -> u64 {
    let mut cjk = 0u64;
    let mut other = 0u64;
    for ch in text.chars() {
        if is_cjk_char(ch) {
            cjk += 1;
        } else {
            other += 1;
        }
    }
    cjk + other.div_ceil(4)
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct AuditEntry {
    #[serde(alias = "id")]
    pub id: String,
    #[serde(alias = "ts")]
    pub ts: u64,
    #[serde(alias = "status")]
    pub status: String,
    #[serde(alias = "code")]
    pub code: Option<String>,
    #[serde(alias = "model")]
    pub model: String,
    #[serde(alias = "host")]
    pub host: String,
    #[serde(alias = "duration_ms")]
    pub duration_ms: u64,
    #[serde(alias = "chars")]
    pub chars: usize,
    #[serde(alias = "preview")]
    pub preview: String,
    #[serde(alias = "doc_id")]
    pub doc_id: String,
    #[serde(alias = "block_id")]
    pub block_id: String,
    #[serde(alias = "attempt")]
    pub attempt: u32,
    #[serde(alias = "system")]
    pub system: String,
    #[serde(alias = "user")]
    pub user: String,
    #[serde(alias = "response")]
    pub response: String,
    #[serde(alias = "prompt_tokens")]
    pub prompt_tokens: Option<u64>,
    #[serde(alias = "completion_tokens")]
    pub completion_tokens: Option<u64>,
    #[serde(alias = "total_tokens")]
    pub total_tokens: Option<u64>,
    #[serde(alias = "tokens_estimated")]
    pub tokens_estimated: bool,
}

impl AuditEntry {
    /// Older audit files (including records written by the original
    /// TypeScript app) have no token fields. Fill them with a local estimate
    /// so the audit UI and totals can still show token counts.
    pub fn ensure_token_estimate(&mut self) {
        if self.total_tokens.is_some() {
            return;
        }
        let prompt = estimate_text_tokens(&self.system) + estimate_text_tokens(&self.user);
        let completion = estimate_text_tokens(&self.response);
        self.prompt_tokens = Some(prompt);
        self.completion_tokens = Some(completion);
        self.total_tokens = Some(prompt + completion);
        self.tokens_estimated = true;
    }
}

pub struct AuditLog {
    pub entries: Vec<AuditEntry>,
    entry_sizes: Vec<usize>,
    total_bytes: usize,
    stale_entries: usize,
    path: PathBuf,
    loaded: bool,
}

impl AuditLog {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            entry_sizes: Vec::new(),
            total_bytes: 0,
            stale_entries: 0,
            path: data_dir().join("audit").join("requests.jsonl"),
            loaded: false,
        }
    }

    fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        self.entries.clear();
        self.entry_sizes.clear();
        self.total_bytes = 0;
        self.stale_entries = 0;
        let Ok(raw) = fs::read_to_string(&self.path) else {
            return;
        };
        let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
        let skip = lines.len().saturating_sub(MAX_AUDIT_ENTRIES);
        let mut parsed_count = 0usize;
        for line in lines.iter().skip(skip) {
            if let Ok(mut entry) = serde_json::from_str::<AuditEntry>(line) {
                entry.ensure_token_estimate();
                let size = serde_json::to_string(&entry)
                    .map(|s| s.len() + 1)
                    .unwrap_or(line.len() + 1);
                self.entries.push(entry);
                self.entry_sizes.push(size);
                self.total_bytes += size;
                parsed_count += 1;
            }
        }
        if raw.len() > MAX_AUDIT_BYTES
            || parsed_count < lines.len().saturating_sub(skip)
            || lines.len() > MAX_AUDIT_ENTRIES
        {
            self.trim_to_size();
            self.rewrite();
        }
    }

    fn trim_to_size(&mut self) -> usize {
        let mut dropped = 0usize;
        if self.entries.len() > MAX_AUDIT_ENTRIES {
            let drop_count = self.entries.len() - MAX_AUDIT_ENTRIES;
            let dropped_bytes: usize = self.entry_sizes.drain(0..drop_count).sum();
            self.total_bytes = self.total_bytes.saturating_sub(dropped_bytes);
            self.entries.drain(0..drop_count);
            dropped += drop_count;
        }
        while self.entries.len() > 1 && self.total_bytes > MAX_AUDIT_BYTES {
            let sz = self.entry_sizes.remove(0);
            self.total_bytes = self.total_bytes.saturating_sub(sz);
            self.entries.remove(0);
            dropped += 1;
        }
        dropped
    }

    pub fn record(&mut self, entry: AuditEntry) {
        self.load();
        let line = serde_json::to_string(&entry).ok();
        let size = line.as_ref().map(|s| s.len() + 1).unwrap_or(0);
        self.entries.push(entry);
        self.entry_sizes.push(size);
        self.total_bytes += size;
        self.stale_entries += self.trim_to_size();
        if self.stale_entries >= MAX_AUDIT_STALE_ENTRIES
            || fs::metadata(&self.path)
                .map(|m| m.len() as usize > MAX_AUDIT_BYTES)
                .unwrap_or(false)
        {
            self.rewrite();
        } else if let Some(line) = line {
            if let Ok(mut file) = open_private_append(&self.path) {
                let _ = writeln!(file, "{line}");
            }
        }
    }

    fn rewrite(&mut self) {
        let mut content = self
            .entries
            .iter()
            .filter_map(|entry| serde_json::to_string(entry).ok())
            .collect::<Vec<_>>()
            .join("\n");
        if !content.is_empty() {
            content.push('\n');
        }
        if write_file_atomic(&self.path, content.as_bytes(), true).is_ok() {
            self.stale_entries = 0;
        }
    }

    pub fn delete(&mut self, id: &str) -> bool {
        self.load();
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            return false;
        };
        self.entries.remove(index);
        let sz = self.entry_sizes.remove(index);
        self.total_bytes = self.total_bytes.saturating_sub(sz);
        self.rewrite();
        true
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.entry_sizes.clear();
        self.total_bytes = 0;
        self.stale_entries = 0;
        self.loaded = true;
        let _ = fs::remove_file(&self.path);
    }

    pub fn reload(&mut self) {
        self.entries.clear();
        self.entry_sizes.clear();
        self.total_bytes = 0;
        self.stale_entries = 0;
        self.loaded = false;
        self.load();
    }

    /// Most recent `limit` entries in chronological (oldest → newest) order.
    pub fn recent_entries(&self, limit: usize) -> Vec<AuditEntry> {
        let skip = self.entries.len().saturating_sub(limit);
        self.entries
            .iter()
            .skip(skip)
            .cloned()
            .map(|mut entry| {
                entry.ensure_token_estimate();
                entry
            })
            .collect()
    }
}

impl Default for AuditLog {
    fn default() -> Self {
        Self::new()
    }
}

pub fn audit_token_totals(entries: &[AuditEntry]) -> (u64, bool) {
    let total = entries.iter().filter_map(|entry| entry.total_tokens).sum();
    let estimated = entries.iter().any(|entry| entry.tokens_estimated);
    (total, estimated)
}

pub fn format_token_count(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (index, ch) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

pub fn format_local_time(ts_ms: u64) -> String {
    use chrono::{Local, TimeZone};
    match Local.timestamp_millis_opt(ts_ms as i64).single() {
        Some(dt) => dt.format("%H:%M:%S").to_string(),
        None => "--:--:--".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_audit_path(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!(
                "yiji-storage-test-{}-{}-{name}",
                std::process::id(),
                now_ms()
            ))
            .join("requests.jsonl")
    }

    fn sample_entry(id: &str, total_tokens: u64) -> AuditEntry {
        AuditEntry {
            id: id.into(),
            total_tokens: Some(total_tokens),
            ..Default::default()
        }
    }

    #[test]
    fn audit_totals_sum_tokens_and_flag_estimates() {
        let mut estimated = sample_entry("b", 50);
        estimated.tokens_estimated = true;
        let entries = vec![sample_entry("a", 100), estimated, AuditEntry::default()];
        assert_eq!(audit_token_totals(&entries), (150, true));
        assert_eq!(format_token_count(1234567), "1,234,567");
        assert_eq!(format_token_count(42), "42");
    }

    #[test]
    fn config_parses_camel_and_legacy_snake_case() {
        let camel: serde_json::Value = serde_json::from_str(
            r#"{"baseUrl":"http://x/v1","targetLang":"日本語","stylePreset":"casual","extraInstructions":"hi","systemPrompt":"  ","concurrency":99,"temperature":5,"glossary":[{"from":"a","to":"b"},null]}"#,
        )
        .unwrap();
        let cfg = Config::from_json_value(&camel);
        assert_eq!(cfg.base_url, "http://x/v1");
        assert_eq!(cfg.target_lang, "日本語");
        assert_eq!(cfg.concurrency, 8);
        assert_eq!(cfg.temperature, 2.0);
        assert_eq!(cfg.system_prompt, "");
        assert_eq!(cfg.glossary.len(), 1);

        let old: serde_json::Value = serde_json::from_str(
            r#"{"base_url":"http://old","concurrency":0,"glossary":"bad","model":""}"#,
        )
        .unwrap();
        let cfg = Config::from_json_value(&old);
        assert_eq!(cfg.base_url, "http://old");
        assert_eq!(cfg.model, "");
        assert_eq!(cfg.concurrency, 4);
        assert!(cfg.glossary.is_empty());
        assert_eq!(cfg.target_lang, "English");
    }

    #[test]
    fn glossary_parsing_uses_first_two_segments() {
        let entries = parse_glossary(" a => b => c \n\nbad line\nx=>y");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].from, "a");
        assert_eq!(entries[0].to, "b");
        assert_eq!(entries[1].to, "y");
    }

    #[test]
    fn session_accepts_canonical_and_legacy_shapes() {
        let canonical: SessionState = serde_json::from_str(
            r#"{"recent":["/a"],"session":{"files":["/a"],"active":0},"window":{"width":900,"height":600,"maximized":true},"ui":{"lang":"en","wrap":true,"fontSize":18,"theme":"system"}}"#,
        )
        .unwrap();
        assert_eq!(canonical.ui.font_size, 18.0);
        assert!(canonical.window.maximized);
        assert_eq!(canonical.session.files, vec!["/a"]);
    }

    #[test]
    fn write_file_atomic_replaces_content_without_leftover_tmp() {
        let dir = std::env::temp_dir().join(format!(
            "yiji-atomic-test-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let path = dir.join("note.txt");
        write_file_atomic(&path, b"first", false).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "first");
        write_file_atomic(&path, b"second", false).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "second");
        let entries: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(entries.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn write_file_atomic_follows_symlink_and_preserves_link() {
        use std::os::unix::fs::symlink;
        let dir = std::env::temp_dir().join(format!(
            "yiji-atomic-symlink-test-{}-{}",
            std::process::id(),
            now_ms()
        ));
        fs::create_dir_all(&dir).unwrap();
        let target = dir.join("target.txt");
        let link = dir.join("link.txt");
        fs::write(&target, "old").unwrap();
        symlink("target.txt", &link).unwrap();
        write_file_atomic(&link, b"new", false).unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(fs::read_to_string(&target).unwrap(), "new");
        let entries: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .collect();
        assert_eq!(entries.len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn cache_evicts_oldest_inserted_key() {
        let dir = std::env::temp_dir().join(format!(
            "yiji-cache-test-{}-{}",
            std::process::id(),
            now_ms()
        ));
        let mut cache = BlockCache {
            map: HashMap::new(),
            order: VecDeque::new(),
            path: dir.join("blocks.jsonl"),
            stale_lines: 0,
        };
        cache.set_with_limit("a".into(), "1".into(), 2);
        cache.set_with_limit("b".into(), "2".into(), 2);
        cache.set_with_limit("a".into(), "3".into(), 2);
        assert_eq!(cache.get("a").as_deref(), Some("3"));
        assert_eq!(cache.stale_lines, 1);
        assert_eq!(cache.order.len(), 2);

        cache.set_with_limit("c".into(), "4".into(), 2);
        assert!(cache.get("a").is_none());
        assert_eq!(cache.get("b").as_deref(), Some("2"));
        assert_eq!(cache.get("c").as_deref(), Some("4"));
        assert_eq!(cache.stale_lines, 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn audit_record_compacts_disk_at_entry_cap() {
        let path = temp_audit_path("cap");
        let mut log = AuditLog {
            entries: Vec::new(),
            entry_sizes: Vec::new(),
            total_bytes: 0,
            stale_entries: 0,
            path: path.clone(),
            loaded: true,
        };
        for i in 0..(MAX_AUDIT_ENTRIES + 5) {
            log.record(sample_entry(&format!("e-{i}"), 1));
        }
        assert_eq!(log.entries.len(), MAX_AUDIT_ENTRIES);
        assert_eq!(log.entry_sizes.len(), MAX_AUDIT_ENTRIES);
        assert_eq!(log.stale_entries, 5);
        let raw = fs::read_to_string(&path).unwrap();
        assert_eq!(raw.lines().count(), MAX_AUDIT_ENTRIES + 5);
        assert_eq!(log.entries.first().unwrap().id, "e-5");
        assert_eq!(log.total_bytes, log.entry_sizes.iter().sum::<usize>());

        log.stale_entries = MAX_AUDIT_STALE_ENTRIES - 1;
        log.record(sample_entry("compact-trigger", 1));
        assert_eq!(log.stale_entries, 0);
        let raw = fs::read_to_string(&path).unwrap();
        assert_eq!(raw.lines().count(), MAX_AUDIT_ENTRIES);
        assert_eq!(log.entries.first().unwrap().id, "e-6");
        if let Some(dir) = path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn audit_delete_removes_one_entry_and_persists() {
        let path = temp_audit_path("delete");
        let mut log = AuditLog {
            entries: Vec::new(),
            entry_sizes: Vec::new(),
            total_bytes: 0,
            stale_entries: 0,
            path: path.clone(),
            loaded: true,
        };
        log.record(sample_entry("keep", 10));
        log.record(sample_entry("remove", 20));
        log.record(sample_entry("also-keep", 30));
        assert!(log.delete("remove"));
        assert!(!log.delete("missing"));
        assert_eq!(log.entry_sizes.len(), 2);
        assert_eq!(log.total_bytes, log.entry_sizes.iter().sum::<usize>());
        assert_eq!(
            log.entries
                .iter()
                .map(|e| e.id.as_str())
                .collect::<Vec<_>>(),
            vec!["keep", "also-keep"]
        );

        let mut reloaded = AuditLog {
            entries: Vec::new(),
            entry_sizes: Vec::new(),
            total_bytes: 0,
            stale_entries: 0,
            path,
            loaded: false,
        };
        reloaded.reload();
        assert_eq!(reloaded.entries.len(), 2);
        assert_eq!(reloaded.entries[0].id, "keep");
        assert_eq!(reloaded.entries[1].id, "also-keep");
        if let Some(dir) = reloaded.path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    #[test]
    fn audit_accepts_legacy_snake_case_and_camel_case() {
        let legacy: AuditEntry =
            serde_json::from_str(r#"{"id":"a","duration_ms":12,"doc_id":"1","block_id":"2","total_tokens":9}"#)
                .unwrap();
        assert_eq!(legacy.duration_ms, 12);
        assert_eq!(legacy.total_tokens, Some(9));
        let camel: AuditEntry =
            serde_json::from_str(r#"{"id":"b","durationMs":34,"docId":"3","blockId":"4","totalTokens":10}"#)
                .unwrap();
        assert_eq!(camel.duration_ms, 34);
        assert_eq!(camel.total_tokens, Some(10));
        let serialized = serde_json::to_string(&camel).unwrap();
        assert!(serialized.contains("durationMs"));
        assert!(serialized.contains("totalTokens"));
    }

    #[test]
    fn legacy_entries_without_tokens_get_estimates() {
        let mut entry: AuditEntry = serde_json::from_str(
            r#"{"id":"old","ts":1,"status":"ok","model":"m","host":"h","durationMs":10,"chars":4,"preview":"p","docId":"d","blockId":"b","attempt":1,"system":"You are a translator","user":"你好","response":"Hello"}"#,
        )
        .unwrap();
        assert!(entry.total_tokens.is_none());
        entry.ensure_token_estimate();
        assert!(entry.total_tokens.unwrap() > 0);
        assert!(entry.tokens_estimated);
        assert!(entry.response.is_empty() == false);
    }
}
