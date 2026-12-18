use crate::storage::{AuditEntry, AuditLog, BlockCache, Config, GlossaryEntry, now_ms};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc::{self, Receiver, Sender}};
use std::thread;
use std::time::{Duration, Instant};

pub const DEFAULT_SYSTEM_PROMPT: &str = "You are a professional {{sourceLang}} to {{targetLang}} translator working on plain text.

Rules:

Output only the translation of the given block. No preamble, no notes, no wrapping code fence.
Preserve line breaks, list markers and punctuation exactly as they appear.
Tokens like ⟦0⟧ are placeholders for code, links and URLs. Copy them verbatim, in place. Never translate, reorder, or drop them.
Keep the same number of lines as the source block.
If the block is already in {{targetLang}}, return it unchanged.
Style: {{style}}
Additional requirements: {{extra}}
{{glossary}}";

pub const STYLE_PRESETS: &[(&str, &str)] = &[
    ("technical", "Concise technical documentation: active voice, one idea per sentence, no filler."),
    ("readme", "Polished open-source README: short paragraphs, imperative mood for instructions."),
    ("academic", "Formal academic prose: precise terminology, explicit logical connectives."),
    ("literal", "Literal translation: preserve sentence boundaries and structure; optimise for traceability over fluency."),
    ("casual", "Natural conversational prose: contractions allowed, light and direct."),
];

pub const STYLE_IDS: &[&str] = &["technical", "readme", "academic", "literal", "casual"];
pub const TARGET_LANGS: &[&str] = &["English", "日本語", "한국어", "繁體中文"];

#[derive(Clone, Debug)]
pub struct Block {
    pub id: String,
    pub line: usize,
    pub end_line: usize,
    pub char_start: usize,
    pub char_end: usize,
    pub text: String,
    pub translatable: bool,
}

#[derive(Clone, Debug)]
pub struct PlanBlock {
    pub id: String,
    pub line: usize,
    pub end_line: usize,
    pub char_start: usize,
    pub char_end: usize,
    pub source: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockPhase {
    Start,
    Done,
    Error,
}

#[derive(Clone, Debug)]
pub enum TranslateEvent {
    Plan { doc_id: u64, blocks: Vec<PlanBlock>, total: usize },
    Block { doc_id: u64, id: String, phase: BlockPhase, text: Option<String>, code: Option<String> },
    Delta { doc_id: u64, id: String, text: String },
    Complete { doc_id: u64, cancelled: bool, errors: usize },
}

/// Split plain text into paragraphs separated by blank lines, keeping 1-based
/// line ranges and character offsets for source/translation scroll anchors.
pub fn split_paragraphs(source: &str) -> Vec<Block> {
    let mut lines: Vec<(&str, usize)> = Vec::new();
    let mut char_offset = 0usize;
    for line in source.split('\n') {
        lines.push((line, char_offset));
        char_offset += line.chars().count() + 1;
    }

    let mut blocks = Vec::new();
    let mut start: Option<usize> = None;
    let flush = |blocks: &mut Vec<Block>, start: usize, end: usize| {
        let text = lines[start..end]
            .iter()
            .map(|(line, _)| *line)
            .collect::<Vec<_>>()
            .join("\n");
        let char_start = lines[start].1;
        let last = lines[end - 1];
        let char_end = last.1 + last.0.chars().count();
        blocks.push(Block {
            id: (start + 1).to_string(),
            line: start + 1,
            end_line: end,
            char_start,
            char_end,
            translatable: !text.trim().is_empty(),
            text,
        });
    };

    for index in 0..lines.len() {
        if lines[index].0.trim().is_empty() {
            if let Some(s) = start.take() {
                flush(&mut blocks, s, index);
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    if let Some(s) = start.take() {
        flush(&mut blocks, s, lines.len());
    }
    blocks
}

pub fn needs_translation(text: &str, target_lang: &str) -> bool {
    if target_lang.to_ascii_lowercase().starts_with("english") {
        text.chars().any(|c| ('\u{3400}'..='\u{9fff}').contains(&c)
            || ('\u{f900}'..='\u{faff}').contains(&c))
    } else {
        !text.trim().is_empty()
    }
}

pub fn style_text(config: &Config) -> String {
    if config.style_preset == "custom" {
        let custom = config.custom_style.trim();
        if !custom.is_empty() {
            return custom.to_string();
        }
    }
    STYLE_PRESETS
        .iter()
        .find(|(id, _)| *id == config.style_preset)
        .map(|(_, text)| (*text).to_string())
        .unwrap_or_else(|| STYLE_PRESETS[0].1.to_string())
}

fn glossary_block(entries: &[GlossaryEntry]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let mut lines = vec!["Glossary (apply when the source term appears):".to_string()];
    for entry in entries {
        lines.push(format!("- {} => {}", entry.from, entry.to));
    }
    lines.join("\n")
}

pub fn build_system_prompt(config: &Config, block_text: &str) -> String {
    let template = if config.system_prompt.trim().is_empty() {
        DEFAULT_SYSTEM_PROMPT
    } else {
        config.system_prompt.trim()
    };
    let source_lang = if config.source_lang == "auto" {
        "the source language".to_string()
    } else {
        config.source_lang.clone()
    };
    let glossary: Vec<GlossaryEntry> = config
        .glossary
        .iter()
        .filter(|entry| !entry.from.is_empty() && block_text.contains(&entry.from))
        .cloned()
        .collect();
    let mut resolved = template
        .replace("{{sourceLang}}", &source_lang)
        .replace("{{targetLang}}", &config.target_lang)
        .replace("{{style}}", &style_text(config))
        .replace("{{extra}}", &config.extra_instructions)
        .replace("{{glossary}}", &glossary_block(&glossary));
    while resolved.contains("\n\n\n") {
        resolved = resolved.replace("\n\n\n", "\n\n");
    }
    resolved.trim().to_string()
}

pub fn cache_key(block_text: &str, config: &Config) -> String {
    #[derive(serde::Serialize)]
    struct Glossary<'a> {
        from: &'a str,
        to: &'a str,
    }
    #[derive(serde::Serialize)]
    struct Payload<'a> {
        v: &'static str,
        text: &'a str,
        source: &'a str,
        target: &'a str,
        style: &'a str,
        custom: &'a str,
        extra: &'a str,
        system: &'a str,
        model: &'a str,
        glossary: Vec<Glossary<'a>>,
    }
    let payload = Payload {
        v: "v2",
        text: block_text,
        source: &config.source_lang,
        target: &config.target_lang,
        style: &config.style_preset,
        custom: &config.custom_style,
        extra: &config.extra_instructions,
        system: &config.system_prompt,
        model: &config.model,
        glossary: config
            .glossary
            .iter()
            .map(|entry| Glossary { from: &entry.from, to: &entry.to })
            .collect(),
    };
    let json = serde_json::to_string(&payload).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(json.as_bytes());
    hex::encode(hasher.finalize())
}

pub struct MaskResult {
    pub text: String,
    pub values: Vec<String>,
}

fn placeholder(index: usize) -> String {
    format!("⟦{index}⟧")
}

fn find_next(input: &str, from: usize, needle: &str) -> Option<usize> {
    input[from..].find(needle).map(|offset| from + offset)
}

fn find_before_newline(input: &str, from: usize, ch: char) -> Option<usize> {
    input[from..].char_indices().find_map(|(offset, c)| {
        if c == '\n' {
            None
        } else if c == ch {
            Some(from + offset)
        } else {
            None
        }
    })
}

fn mask_fenced(input: &str, mut start: usize, _values: &mut Vec<String>) -> Option<(usize, usize)> {
    loop {
        let open = find_next(input, start, "```")?;
        let content_start = open + 3;
        if let Some(close) = find_next(input, content_start, "```") {
            return Some((open, close + 3));
        }
        start = input[open..].char_indices().nth(1).map(|(i, _)| open + i).unwrap_or(input.len());
        if start >= input.len() {
            return None;
        }
    }
}

pub fn mask(input: &str) -> MaskResult {
    let mut values: Vec<String> = Vec::new();

    // Fenced code first: its content may contain anything, including backticks.
    let mut text = {
        let mut cursor = 0usize;
        let mut out = String::with_capacity(input.len());
        while let Some((start, end)) = mask_fenced(input, cursor, &mut values) {
            out.push_str(&input[cursor..start]);
            let index = values.len();
            values.push(input[start..end].to_string());
            out.push_str(&placeholder(index));
            cursor = end;
        }
        out.push_str(&input[cursor..]);
        out
    };

    // Inline code spans.
    text = {
        let mut cursor = 0usize;
        let mut out = String::with_capacity(text.len());
        while let Some(open) = find_next(&text, cursor, "`") {
            out.push_str(&text[cursor..open]);
            if let Some(close) = find_before_newline(&text, open + 1, '`') {
                let index = values.len();
                values.push(text[open..=close].to_string());
                out.push_str(&placeholder(index));
                cursor = close + 1;
            } else {
                out.push('`');
                cursor = open + 1;
            }
        }
        out.push_str(&text[cursor..]);
        out
    };

    // Link and image targets: keep the visible text translatable, mask only the URL part.
    text = {
        let mut out = String::with_capacity(text.len());
        let mut cursor = 0usize;
        while let Some(open) = find_next(&text, cursor, "](") {
            let url_start = open + 2;
            let found = find_before_newline(&text, url_start, ')');
            match found {
                Some(close) => {
                    out.push_str(&text[cursor..url_start]);
                    let index = values.len();
                    values.push(text[url_start..close].to_string());
                    out.push_str(&placeholder(index));
                    out.push(')');
                    cursor = close + 1;
                }
                None => {
                    out.push_str(&text[cursor..url_start]);
                    cursor = url_start;
                }
            }
        }
        out.push_str(&text[cursor..]);
        out
    };

    // Bare URLs.
    text = {
        let mut cursor = 0usize;
        let mut out = String::with_capacity(text.len());
        while cursor < text.len() {
            let rest = &text[cursor..];
            let relative = match (rest.find("https://"), rest.find("http://")) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            let Some(rel) = relative else {
                out.push_str(rest);
                break;
            };
            let start = cursor + rel;
            out.push_str(&text[cursor..start]);
            let mut end = start;
            for (offset, c) in text[start..].char_indices() {
                if c.is_whitespace() || matches!(c, ')' | '>' | ']') {
                    break;
                }
                end = start + offset + c.len_utf8();
            }
            if end > start {
                let index = values.len();
                values.push(text[start..end].to_string());
                out.push_str(&placeholder(index));
                cursor = end;
            } else {
                out.push_str(&text[start..start + 1]);
                cursor = start + 1;
            }
        }
        text = out;
        text
    };

    // Inline HTML tags.
    text = {
        let mut cursor = 0usize;
        let mut out = String::with_capacity(text.len());
        while let Some(open) = find_next(&text, cursor, "<") {
            let bytes = text.as_bytes();
            let next = bytes.get(open + 1).copied();
            let after_slash = if matches!(next, Some(b'/')) { bytes.get(open + 2).copied() } else { next };
            let is_tag = after_slash.map(|b| b.is_ascii_alphabetic()).unwrap_or(false);
            if is_tag {
                if let Some(close) = find_before_newline(&text, open + 1, '>') {
                    out.push_str(&text[cursor..open]);
                    let index = values.len();
                    values.push(text[open..=close].to_string());
                    out.push_str(&placeholder(index));
                    cursor = close + 1;
                    continue;
                }
            }
            let step = text[open..].char_indices().nth(1).map(|(i, _)| open + i).unwrap_or(text.len());
            out.push_str(&text[cursor..step]);
            cursor = step;
        }
        out.push_str(&text[cursor..]);
        out
    };

    MaskResult { text, values }
}

fn find_placeholder(text: &str, from: usize) -> Option<(usize, usize, String)> {
    let mut cursor = from;
    while cursor < text.len() {
        let ch = text[cursor..].chars().next()?;
        if ch != '⟦' {
            cursor += ch.len_utf8();
            continue;
        }
        let digits_start = cursor + ch.len_utf8();
        let mut end = digits_start;
        let mut digits = String::new();
        let mut closed = false;
        while end < text.len() {
            let next = text[end..].chars().next()?;
            if next == '⟧' {
                closed = true;
                break;
            }
            if next.is_ascii_digit() {
                digits.push(next);
                end += next.len_utf8();
            } else {
                break;
            }
        }
        if closed && !digits.is_empty() {
            return Some((cursor, end + '⟧'.len_utf8(), digits));
        }
        cursor = digits_start;
    }
    None
}

fn placeholder_sequence(text: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut cursor = 0usize;
    while let Some((_, end, digits)) = find_placeholder(text, cursor) {
        result.push(digits);
        cursor = end;
    }
    result
}

pub fn placeholders_intact(masked: &str, translated: &str) -> bool {
    placeholder_sequence(masked) == placeholder_sequence(translated)
}

pub fn restore(text: &str, values: &[String]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    while cursor < text.len() {
        if let Some((start, end, digits)) = find_placeholder(text, cursor) {
            out.push_str(&text[cursor..start]);
            match digits.parse::<usize>().ok().and_then(|i| values.get(i)) {
                Some(value) => out.push_str(value),
                None => out.push_str(&text[start..end]),
            }
            cursor = end;
        } else {
            out.push_str(&text[cursor..]);
            break;
        }
    }
    out
}

fn classify_error(failure: &StreamFailure) -> &'static str {
    match failure.status {
        Some(401 | 403) => "auth",
        Some(429) => "rate",
        Some(500..=599) => "server",
        _ if failure.network => "network",
        _ if failure.message.starts_with("PLACEHOLDERS") => "placeholders",
        _ if failure.message == "EMPTY" => "empty",
        _ => "unknown",
    }
}

fn host_of(base_url: &str) -> String {
    let without_scheme = base_url.split_once("://").map(|(_, rest)| rest).unwrap_or(base_url);
    let authority = without_scheme
        .split(|c| matches!(c, '/' | '?' | '#'))
        .next()
        .unwrap_or("");
    authority.rsplit_once('@').map(|(_, host)| host).unwrap_or(authority).to_string()
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn endpoint(base_url: &str) -> String {
    let trimmed = base_url.trim_end_matches('/');
    if trimmed.ends_with("/chat/completions") {
        trimmed.to_string()
    } else {
        format!("{trimmed}/chat/completions")
    }
}

fn preview(text: &str) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.chars().take(80).collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TokenUsage {
    pub prompt_tokens: Option<u64>,
    pub completion_tokens: Option<u64>,
    pub total_tokens: u64,
    pub estimated: bool,
}

fn extract_usage(parsed: &serde_json::Value) -> Option<TokenUsage> {
    let usage = parsed.get("usage")?.as_object()?;
    let prompt_tokens = usage
        .get("prompt_tokens")
        .or_else(|| usage.get("input_tokens"))
        .and_then(|value| value.as_u64());
    let completion_tokens = usage
        .get("completion_tokens")
        .or_else(|| usage.get("output_tokens"))
        .and_then(|value| value.as_u64());
    let total_tokens = usage
        .get("total_tokens")
        .and_then(|value| value.as_u64())
        .or_else(|| match (prompt_tokens, completion_tokens) {
            (Some(prompt), Some(completion)) => Some(prompt + completion),
            _ => None,
        })?;
    Some(TokenUsage {
        prompt_tokens,
        completion_tokens,
        total_tokens,
        estimated: false,
    })
}

fn is_cjk_char(ch: char) -> bool {
    matches!(
        ch as u32,
        0x3400..=0x9fff | 0xf900..=0xfaff | 0x3040..=0x30ff | 0xac00..=0xd7af
    )
}

fn estimate_text_tokens(text: &str) -> u64 {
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

fn estimate_usage(system: &str, user: &str, response: &str) -> TokenUsage {
    let prompt = estimate_text_tokens(system) + estimate_text_tokens(user);
    let completion = estimate_text_tokens(response);
    TokenUsage {
        prompt_tokens: Some(prompt),
        completion_tokens: Some(completion),
        total_tokens: prompt + completion,
        estimated: true,
    }
}

fn audit_entry(
    status: &str,
    code: Option<&str>,
    config: &Config,
    block: &Block,
    doc_id: u64,
    attempt: u32,
    started: Instant,
    chars: usize,
    system: &str,
    user: &str,
    response: &str,
    usage: Option<TokenUsage>,
) -> AuditEntry {
    static NEXT_AUDIT_ID: AtomicU64 = AtomicU64::new(1);
    let usage = usage.unwrap_or_else(|| estimate_usage(system, user, response));
    AuditEntry {
        id: format!(
            "{}-{}",
            now_ms(),
            NEXT_AUDIT_ID.fetch_add(1, Ordering::SeqCst)
        ),
        ts: now_ms(),
        status: status.to_string(),
        code: code.map(|s| s.to_string()),
        model: config.model.clone(),
        host: host_of(&config.base_url),
        duration_ms: started.elapsed().as_millis() as u64,
        chars,
        preview: preview(&block.text),
        doc_id: doc_id.to_string(),
        block_id: block.id.clone(),
        attempt,
        system: system.to_string(),
        user: user.to_string(),
        response: response.to_string(),
        prompt_tokens: usage.prompt_tokens,
        completion_tokens: usage.completion_tokens,
        total_tokens: Some(usage.total_tokens),
        tokens_estimated: usage.estimated,
    }
}

fn sleep_cancellable(ms: u64, cancel: &AtomicBool) {
    let mut remaining = ms;
    while remaining > 0 && !cancel.load(Ordering::SeqCst) {
        let step = remaining.min(50);
        thread::sleep(Duration::from_millis(step));
        remaining -= step;
    }
}

struct StreamFailure {
    message: String,
    raw: String,
    status: Option<u16>,
    network: bool,
}

struct StreamSuccess {
    raw: String,
    usage: Option<TokenUsage>,
}

fn stream_once(
    client: &reqwest::blocking::Client,
    config: &Config,
    api_key: &str,
    system: &str,
    user: &str,
    tx: &Sender<TranslateEvent>,
    doc_id: u64,
    block_id: &str,
    cancel: &AtomicBool,
    include_usage: bool,
) -> Result<StreamSuccess, StreamFailure> {
    let mut body = serde_json::json!({
        "model": config.model,
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": user},
        ],
        "stream": true,
        "temperature": config.temperature,
    });
    if include_usage {
        body["stream_options"] = serde_json::json!({"include_usage": true});
    }
    let response = client
        .post(endpoint(&config.base_url))
        .header("Authorization", format!("Bearer {api_key}"))
        .header("Content-Type", "application/json")
        .json(&body)
        .send()
        .map_err(|e| StreamFailure {
            message: e.to_string(),
            raw: String::new(),
            status: None,
            network: true,
        })?;
    let status = response.status();
    if !status.is_success() {
        let text = response.text().unwrap_or_default();
        return Err(StreamFailure {
            message: format!("HTTP {}: {}", status.as_u16(), text.chars().take(300).collect::<String>()),
            raw: String::new(),
            status: Some(status.as_u16()),
            network: false,
        });
    }

    let mut raw = String::new();
    let mut usage = None;
    let mut reader = BufReader::new(response);
    let mut line = String::new();
    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(StreamFailure {
                message: "aborted".into(),
                raw,
                status: None,
                network: false,
            });
        }
        line.clear();
        let read = reader.read_line(&mut line).map_err(|e| StreamFailure {
            message: e.to_string(),
            raw: String::new(),
            status: None,
            network: true,
        })?;
        if read == 0 {
            break;
        }
        let trimmed = line.trim();
        let Some(data) = trimmed.strip_prefix("data:") else {
            continue;
        };
        let data = data.trim();
        if data == "[DONE]" {
            break;
        }
        let parsed: serde_json::Value = match serde_json::from_str(data) {
            Ok(value) => value,
            Err(_) => continue,
        };
        if let Some(message) = parsed["error"]["message"].as_str() {
            return Err(StreamFailure {
                message: message.to_string(),
                raw,
                status: None,
                network: false,
            });
        }
        if let Some(found) = extract_usage(&parsed) {
            usage = Some(found);
        }
        if let Some(delta) = parsed["choices"][0]["delta"]["content"].as_str() {
            if !delta.is_empty() {
                raw.push_str(delta);
                let _ = tx.send(TranslateEvent::Delta {
                    doc_id,
                    id: block_id.to_string(),
                    text: delta.to_string(),
                });
            }
        }
    }
    Ok(StreamSuccess { raw, usage })
}

#[allow(clippy::too_many_arguments)]
fn process_block(
    client: &reqwest::blocking::Client,
    block: Block,
    key: String,
    config: &Config,
    api_key: &str,
    cache: &Mutex<BlockCache>,
    audit: &Mutex<AuditLog>,
    tx: &Sender<TranslateEvent>,
    doc_id: u64,
    cancel: &AtomicBool,
    errors: &AtomicUsize,
) {
    const PLACEHOLDER_RULE: &str = "\n6. Your previous attempt lost or reordered ⟦n⟧ placeholders. Copy every placeholder exactly, in its original position.";
    let masked = mask(&block.text);
    let base_system = build_system_prompt(config, &block.text);
    let mut extra_rules = String::new();

    let stream_with_fallback = |system: &str, include_usage: bool| {
        match stream_once(
            client,
            config,
            api_key,
            system,
            &masked.text,
            tx,
            doc_id,
            &block.id,
            cancel,
            include_usage,
        ) {
            Err(failure) if include_usage && matches!(failure.status, Some(400 | 422)) => stream_once(
                client,
                config,
                api_key,
                system,
                &masked.text,
                tx,
                doc_id,
                &block.id,
                cancel,
                false,
            ),
            other => other,
        }
    };

    for attempt in 0..3u32 {
        if cancel.load(Ordering::SeqCst) {
            return;
        }
        let _ = tx.send(TranslateEvent::Block {
            doc_id,
            id: block.id.clone(),
            phase: BlockPhase::Start,
            text: None,
            code: None,
        });
        if attempt > 0 {
            sleep_cancellable(500 * attempt as u64, cancel);
            if cancel.load(Ordering::SeqCst) {
                return;
            }
        }
        let system = format!("{base_system}{extra_rules}");
        let started = Instant::now();
        match stream_with_fallback(&system, true) {
            Ok(success) => {
                if cancel.load(Ordering::SeqCst) {
                    return;
                }
                let raw = success.raw;
                let chars = utf16_len(&masked.text);
                if raw.trim().is_empty() {
                    if let Ok(mut log) = audit.lock() {
                        log.record(audit_entry(
                            "error",
                            Some("empty"),
                            config,
                            &block,
                            doc_id,
                            attempt + 1,
                            started,
                            chars,
                            &system,
                            &masked.text,
                            &raw,
                            success.usage,
                        ));
                    }
                    errors.fetch_add(1, Ordering::SeqCst);
                    let _ = tx.send(TranslateEvent::Block {
                        doc_id,
                        id: block.id.clone(),
                        phase: BlockPhase::Error,
                        text: None,
                        code: Some("empty".into()),
                    });
                    return;
                }
                let valid = placeholders_intact(&masked.text, &raw);
                let code = if valid { None } else { Some("placeholders") };
                if let Ok(mut log) = audit.lock() {
                    log.record(audit_entry(
                        if valid { "ok" } else { "error" },
                        code,
                        config,
                        &block,
                        doc_id,
                        attempt + 1,
                        started,
                        chars,
                        &system,
                        &masked.text,
                        &raw,
                        success.usage,
                    ));
                }
                if valid {
                    let final_text = restore(&raw, &masked.values).trim().to_string();
                    if final_text.is_empty() {
                        if let Ok(mut log) = audit.lock() {
                            log.record(audit_entry(
                                "error",
                                Some("empty"),
                                config,
                                &block,
                                doc_id,
                                attempt + 1,
                                started,
                                chars,
                                &system,
                                &masked.text,
                                &raw,
                                None,
                            ));
                        }
                        errors.fetch_add(1, Ordering::SeqCst);
                        let _ = tx.send(TranslateEvent::Block {
                            doc_id,
                            id: block.id.clone(),
                            phase: BlockPhase::Error,
                            text: None,
                            code: Some("empty".into()),
                        });
                        return;
                    }
                    if let Ok(mut cache) = cache.lock() {
                        cache.set(key.clone(), final_text.clone());
                    }
                    let _ = tx.send(TranslateEvent::Block {
                        doc_id,
                        id: block.id.clone(),
                        phase: BlockPhase::Done,
                        text: Some(final_text),
                        code: None,
                    });
                    return;
                }
                extra_rules.push_str(PLACEHOLDER_RULE);
                if attempt == 2 {
                    errors.fetch_add(1, Ordering::SeqCst);
                    let _ = tx.send(TranslateEvent::Block {
                        doc_id,
                        id: block.id.clone(),
                        phase: BlockPhase::Error,
                        text: None,
                        code: Some("placeholders".into()),
                    });
                    return;
                }
            }
            Err(failure) => {
                if cancel.load(Ordering::SeqCst) {
                    return;
                }
                let code = classify_error(&failure);
                if let Ok(mut log) = audit.lock() {
                    log.record(audit_entry(
                        "error",
                        Some(code),
                        config,
                        &block,
                        doc_id,
                        attempt + 1,
                        started,
                        utf16_len(&masked.text),
                        &system,
                        &masked.text,
                        &failure.raw,
                        None,
                    ));
                }
                let retryable = matches!(code, "rate" | "server" | "network");
                if retryable && attempt < 2 {
                    sleep_cancellable(800 * (attempt as u64 + 1), cancel);
                    continue;
                }
                errors.fetch_add(1, Ordering::SeqCst);
                let _ = tx.send(TranslateEvent::Block {
                    doc_id,
                    id: block.id.clone(),
                    phase: BlockPhase::Error,
                    text: None,
                    code: Some(code.to_string()),
                });
                return;
            }
        }
    }
}

pub fn spawn_translation(
    doc_id: u64,
    text: String,
    mut config: Config,
    api_key: String,
    cache: Arc<Mutex<BlockCache>>,
    audit: Arc<Mutex<AuditLog>>,
) -> (Receiver<TranslateEvent>, Arc<AtomicBool>) {
    config.normalize();
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_worker = cancel.clone();
    if api_key.trim().is_empty() {
        let _ = tx.send(TranslateEvent::Complete {
            doc_id,
            cancelled: false,
            errors: 0,
        });
        return (rx, cancel);
    }

    let blocks = split_paragraphs(&text);
    let plan: Vec<PlanBlock> = blocks
        .iter()
        .map(|block| PlanBlock {
            id: block.id.clone(),
            line: block.line,
            end_line: block.end_line,
            char_start: block.char_start,
            char_end: block.char_end,
            source: block.text.clone(),
        })
        .collect();
    let targets: Vec<Block> = blocks
        .iter()
        .filter(|b| b.translatable && needs_translation(&b.text, &config.target_lang))
        .cloned()
        .collect();
    let total = targets.len();
    let _ = tx.send(TranslateEvent::Plan { doc_id, blocks: plan, total });

    thread::spawn(move || {
        for block in &blocks {
            if !block.translatable || !needs_translation(&block.text, &config.target_lang) {
                let _ = tx.send(TranslateEvent::Block {
                    doc_id,
                    id: block.id.clone(),
                    phase: BlockPhase::Done,
                    text: Some(block.text.clone()),
                    code: None,
                });
            }
        }

        let mut misses: VecDeque<(Block, String)> = VecDeque::new();
        for block in targets {
            let key = cache_key(&block.text, &config);
            let hit = cache.lock().ok().and_then(|c| c.get(&key));
            if let Some(value) = hit {
                let _ = tx.send(TranslateEvent::Block {
                    doc_id,
                    id: block.id.clone(),
                    phase: BlockPhase::Start,
                    text: None,
                    code: None,
                });
                let _ = tx.send(TranslateEvent::Block {
                    doc_id,
                    id: block.id.clone(),
                    phase: BlockPhase::Done,
                    text: Some(value),
                    code: None,
                });
            } else {
                misses.push_back((block, key));
            }
        }

        let queue = Arc::new(Mutex::new(misses));
        let errors = Arc::new(AtomicUsize::new(0));
        let client = reqwest::blocking::Client::builder()
            .timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_else(|_| reqwest::blocking::Client::new());
        let config = Arc::new(config);
        let cache = Arc::clone(&cache);
        let audit = Arc::clone(&audit);
        let workers = config.concurrency.clamp(1, 8);
        let mut handles = Vec::new();
        for _ in 0..workers {
            let queue = Arc::clone(&queue);
            let tx = tx.clone();
            let cancel = Arc::clone(&cancel_worker);
            let config = Arc::clone(&config);
            let key = api_key.clone();
            let cache = Arc::clone(&cache);
            let audit = Arc::clone(&audit);
            let errors = Arc::clone(&errors);
            let client = client.clone();
            handles.push(thread::spawn(move || loop {
                if cancel.load(Ordering::SeqCst) {
                    break;
                }
                let next = queue.lock().ok().and_then(|mut q| q.pop_front());
                let Some((block, cache_key)) = next else {
                    break;
                };
                process_block(
                    &client,
                    block,
                    cache_key,
                    &config,
                    &key,
                    &cache,
                    &audit,
                    &tx,
                    doc_id,
                    &cancel,
                    &errors,
                );
            }));
        }
        for handle in handles {
            let _ = handle.join();
        }
        let _ = tx.send(TranslateEvent::Complete {
            doc_id,
            cancelled: cancel_worker.load(Ordering::SeqCst),
            errors: errors.load(Ordering::SeqCst),
        });
    });

    (rx, cancel)
}

#[cfg(test)]
#[path = "translate_tests.rs"]
mod tests;
