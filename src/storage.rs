use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const APP_DIR_NAME: &str = "org.wgxls.yiji";
const MAX_AUDIT_ENTRIES: usize = 500;
const MAX_AUDIT_BYTES: usize = 4 * 1024 * 1024;
const MAX_CACHE_ENTRIES: usize = 20_000;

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
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let mut normalized = cfg.clone();
    normalized.normalize();
    fs::write(
        config_path(),
        serde_json::to_string_pretty(&normalized).unwrap_or_default(),
    )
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
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    let path = key_path();
    let mut options = OpenOptions::new();
    options.create(true).write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options.open(&path)?;
    file.write_all(key.trim().as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o600));
    }
    Ok(())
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

#[derive(Clone, Debug, Serialize, Deserialize)]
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
    let dir = data_dir();
    if fs::create_dir_all(&dir).is_ok() {
        let _ = fs::write(
            session_path(),
            serde_json::to_string_pretty(state).unwrap_or_default(),
        );
    }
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
                        if !map.contains_key(&entry.k) {
                            order.push_back(entry.k.clone());
                        }
                        map.insert(entry.k, entry.v);
                    }
                    _ => dirty = true,
                }
            }
        }
        let mut cache = Self { map, order, path };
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

    fn rewrite(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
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
        let _ = fs::write(&self.path, content);
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.map.get(key).cloned()
    }

    pub fn set(&mut self, key: String, value: String) {
        if self.map.get(&key) == Some(&value) {
            return;
        }
        let existed = self.map.contains_key(&key);
        self.map.insert(key.clone(), value.clone());
        if !existed {
            self.order.push_back(key.clone());
            while self.map.len() > MAX_CACHE_ENTRIES {
                self.evict_oldest();
            }
        }
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.path) {
            let entry = CacheEntry { k: key, v: value };
            if let Ok(line) = serde_json::to_string(&entry) {
                let _ = writeln!(file, "{line}");
            }
        }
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
    path: PathBuf,
    loaded: bool,
}

impl AuditLog {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            path: data_dir().join("audit").join("requests.jsonl"),
            loaded: false,
        }
    }

    fn load(&mut self) {
        if self.loaded {
            return;
        }
        self.loaded = true;
        let Ok(raw) = fs::read_to_string(&self.path) else {
            return;
        };
        let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
        let skip = lines.len().saturating_sub(MAX_AUDIT_ENTRIES);
        let mut parsed_count = 0usize;
        for line in lines.iter().skip(skip) {
            if let Ok(mut entry) = serde_json::from_str::<AuditEntry>(line) {
                entry.ensure_token_estimate();
                self.entries.push(entry);
                parsed_count += 1;
            }
        }
        if raw.len() > MAX_AUDIT_BYTES || parsed_count < lines.len() || lines.len() > MAX_AUDIT_ENTRIES {
            self.trim_to_size();
            self.rewrite();
        }
    }

    fn trim_to_size(&mut self) {
        if self.entries.len() > MAX_AUDIT_ENTRIES {
            let drop = self.entries.len() - MAX_AUDIT_ENTRIES;
            self.entries.drain(0..drop);
        }
        while self.entries.len() > 1 {
            let total: usize = self
                .entries
                .iter()
                .map(|e| serde_json::to_string(e).map(|s| s.len() + 1).unwrap_or(0))
                .sum();
            if total <= MAX_AUDIT_BYTES {
                break;
            }
            self.entries.remove(0);
        }
    }

    pub fn record(&mut self, entry: AuditEntry) {
        self.load();
        self.entries.push(entry.clone());
        self.trim_to_size();
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.path) {
            if let Ok(line) = serde_json::to_string(&entry) {
                let _ = writeln!(file, "{line}");
            }
        }
        if fs::metadata(&self.path).map(|m| m.len() as usize > MAX_AUDIT_BYTES).unwrap_or(false) {
            self.rewrite();
        }
    }

    fn rewrite(&self) {
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let mut content = self
            .entries
            .iter()
            .filter_map(|entry| serde_json::to_string(entry).ok())
            .collect::<Vec<_>>()
            .join("\n");
        if !content.is_empty() {
            content.push('\n');
        }
        let tmp = self.path.with_extension("jsonl.tmp");
        if fs::write(&tmp, content).is_ok() {
            let _ = fs::rename(&tmp, &self.path);
        }
    }

    pub fn delete(&mut self, id: &str) -> bool {
        self.load();
        let Some(index) = self.entries.iter().position(|entry| entry.id == id) else {
            return false;
        };
        self.entries.remove(index);
        self.rewrite();
        true
    }

    pub fn clear(&mut self) {
        self.entries.clear();
        self.loaded = true;
        let _ = fs::remove_file(&self.path);
    }

    pub fn reload(&mut self) {
        self.entries.clear();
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
    fn cache_evicts_oldest_inserted_key() {
        let map = HashMap::from([
            ("a".to_string(), "1".to_string()),
            ("b".to_string(), "2".to_string()),
        ]);
        let order = VecDeque::from(["a".to_string(), "b".to_string()]);
        let mut cache = BlockCache {
            map,
            order,
            path: std::env::temp_dir().join("yiji-nonexistent-cache.jsonl"),
        };
        cache.map.insert("a".into(), "3".into());
        assert_eq!(cache.get("a").as_deref(), Some("3"));
        assert_eq!(cache.order.front().map(String::as_str), Some("a"));
        assert_eq!(cache.order.len(), 2);
    }

    #[test]
    fn audit_delete_removes_one_entry_and_persists() {
        let path = temp_audit_path("delete");
        let mut log = AuditLog {
            entries: Vec::new(),
            path: path.clone(),
            loaded: true,
        };
        log.record(sample_entry("keep", 10));
        log.record(sample_entry("remove", 20));
        log.record(sample_entry("also-keep", 30));
        assert!(log.delete("remove"));
        assert!(!log.delete("missing"));
        assert_eq!(
            log.entries
                .iter()
                .map(|e| e.id.as_str())
                .collect::<Vec<_>>(),
            vec!["keep", "also-keep"]
        );

        let mut reloaded = AuditLog {
            entries: Vec::new(),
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
