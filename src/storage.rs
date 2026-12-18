use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub fn data_dir() -> PathBuf {
    if let Ok(dir) = env::var("YIJI_DATA_DIR") {
        return PathBuf::from(dir);
    }
    if cfg!(target_os = "windows") {
        env::var("APPDATA")
            .ok()
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("yiji")
    } else if cfg!(target_os = "macos") {
        env::var("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|_| PathBuf::from("."))
            .join("Library/Application Support/yiji")
    } else {
        env::var("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .ok()
            .filter(|p| !p.as_os_str().is_empty())
            .or_else(|| env::var("HOME").ok().map(|h| PathBuf::from(h).join(".config")))
            .unwrap_or_else(|| PathBuf::from("."))
            .join("yiji")
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct GlossaryEntry {
    pub from: String,
    pub to: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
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
        self.concurrency = self.concurrency.clamp(1, 8);
        self.temperature = self.temperature.clamp(0.0, 2.0);
        if self.model.trim().is_empty() {
            self.model = Config::default().model;
        }
        if self.base_url.trim().is_empty() {
            self.base_url = Config::default().base_url;
        }
    }
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

pub fn load_config() -> Config {
    let mut cfg = fs::read_to_string(config_path())
        .ok()
        .and_then(|raw| serde_json::from_str::<Config>(&raw).ok())
        .unwrap_or_default();
    cfg.normalize();
    cfg
}

pub fn save_config(cfg: &Config) -> std::io::Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    fs::write(config_path(), serde_json::to_string_pretty(cfg).unwrap_or_default())
}

pub fn key_path() -> PathBuf {
    data_dir().join("key.txt")
}

pub fn load_key() -> String {
    fs::read_to_string(key_path())
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

pub fn save_key(key: &str) -> std::io::Result<()> {
    let dir = data_dir();
    fs::create_dir_all(&dir)?;
    fs::write(key_path(), key.trim().as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(key_path(), fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SessionState {
    pub files: Vec<String>,
    pub active: usize,
    pub font_size: Option<f32>,
    pub lang: Option<String>,
}

pub fn session_path() -> PathBuf {
    data_dir().join("state.json")
}

pub fn load_session() -> SessionState {
    fs::read_to_string(session_path())
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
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

const MAX_CACHE_ENTRIES: usize = 20_000;

#[derive(Serialize, Deserialize)]
struct CacheEntry {
    k: String,
    v: String,
}

pub struct BlockCache {
    map: HashMap<String, String>,
    path: PathBuf,
}

impl BlockCache {
    pub fn load() -> Self {
        let dir = data_dir().join("cache");
        let path = dir.join("blocks.jsonl");
        let mut map = HashMap::new();
        if let Ok(raw) = fs::read_to_string(&path) {
            for line in raw.lines() {
                if let Ok(entry) = serde_json::from_str::<CacheEntry>(line) {
                    if !entry.k.is_empty() {
                        map.insert(entry.k, entry.v);
                    }
                }
            }
        }
        Self { map, path }
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.map.get(key).cloned()
    }

    pub fn set(&mut self, key: String, value: String) {
        if self.map.get(&key) == Some(&value) {
            return;
        }
        self.map.insert(key.clone(), value.clone());
        if self.map.len() > MAX_CACHE_ENTRIES {
            if let Some(old) = self.map.keys().next().cloned() {
                self.map.remove(&old);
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

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AuditEntry {
    pub id: String,
    pub ts: u64,
    pub status: String,
    pub code: Option<String>,
    pub model: String,
    pub host: String,
    pub duration_ms: u64,
    pub chars: usize,
    pub preview: String,
    pub doc_id: String,
    pub block_id: String,
    pub attempt: u32,
    pub system: String,
    pub user: String,
    pub response: String,
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub total_tokens: Option<u64>,
    pub tokens_estimated: bool,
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
        if let Ok(raw) = fs::read_to_string(&self.path) {
            let lines: Vec<&str> = raw.lines().filter(|l| !l.trim().is_empty()).collect();
            let skip = lines.len().saturating_sub(500);
            for line in lines.into_iter().skip(skip) {
                if let Ok(entry) = serde_json::from_str::<AuditEntry>(line) {
                    self.entries.push(entry);
                }
            }
        }
    }

    pub fn record(&mut self, entry: AuditEntry) {
        self.load();
        self.entries.push(entry.clone());
        if self.entries.len() > 500 {
            let drop = self.entries.len() - 500;
            self.entries.drain(0..drop);
        }
        if let Some(parent) = self.path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&self.path) {
            if let Ok(line) = serde_json::to_string(&entry) {
                let _ = writeln!(file, "{line}");
            }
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
        let _ = fs::write(&self.path, content);
    }

    pub fn delete(&mut self, id: &str) -> bool {
        self.load();
        let before = self.entries.len();
        self.entries.retain(|entry| entry.id != id);
        if self.entries.len() == before {
            return false;
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_audit_path(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("yiji-storage-test-{}-{}-{name}", std::process::id(), now_ms()))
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
    fn audit_delete_removes_one_entry_and_persists() {
        let path = temp_audit_path("delete");
        let mut log = AuditLog { entries: Vec::new(), path: path.clone(), loaded: true };
        log.record(sample_entry("keep", 10));
        log.record(sample_entry("remove", 20));
        log.record(sample_entry("also-keep", 30));
        assert!(log.delete("remove"));
        assert!(!log.delete("missing"));
        assert_eq!(log.entries.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), vec!["keep", "also-keep"]);

        let reloaded = AuditLog { entries: Vec::new(), path, loaded: false };
        let mut reloaded = reloaded;
        reloaded.reload();
        assert_eq!(reloaded.entries.len(), 2);
        assert_eq!(reloaded.entries[0].id, "keep");
        assert_eq!(reloaded.entries[1].id, "also-keep");
        if let Some(dir) = reloaded.path.parent() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}
