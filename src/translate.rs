use crate::storage::{AuditEntry, AuditLog, BlockCache, Config, GlossaryEntry, now_ms};
use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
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

fn parse_fence_open(line: &str) -> Option<(char, usize)> {
    let bytes = line.as_bytes();
    let mut lead = 0usize;
    while lead < bytes.len() && bytes[lead] == b' ' && lead < 3 {
        lead += 1;
    }
    let ch = *bytes.get(lead)?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let mut count = 0usize;
    while lead + count < bytes.len() && bytes[lead + count] == ch {
        count += 1;
    }
    if count < 3 {
        return None;
    }
    if ch == b'`' && line[lead + count..].contains('`') {
        return None;
    }
    Some((ch as char, count))
}

fn is_fence_close(line: &str, fence_char: char, min_len: usize) -> bool {
    let bytes = line.as_bytes();
    let mut lead = 0usize;
    while lead < bytes.len() && bytes[lead] == b' ' && lead < 3 {
        lead += 1;
    }
    let target = fence_char as u8;
    let mut count = 0usize;
    while lead + count < bytes.len() && bytes[lead + count] == target {
        count += 1;
    }
    count >= min_len && line[lead + count..].trim().is_empty()
}

/// Split plain text into paragraphs separated by blank lines while keeping
/// fenced code blocks (including blank lines inside them) intact.
pub fn split_paragraphs(source: &str) -> Vec<Block> {
    let mut lines: Vec<(&str, usize)> = Vec::new();
    let mut char_offset = 0usize;
    for line in source.split('\n') {
        lines.push((line, char_offset));
        char_offset += line.chars().count() + 1;
    }

    let mut blocks = Vec::new();
    let mut start: Option<usize> = None;
    let mut fence: Option<(char, usize)> = None;
    let mut pure_fence = false;
    let mut closed_fence_in_block = false;
    let flush = |blocks: &mut Vec<Block>, start: usize, end: usize, is_pure_fence: bool| {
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
            translatable: !is_pure_fence && !text.trim().is_empty(),
            text,
        });
    };

    for index in 0..lines.len() {
        let line = lines[index].0;
        if let Some((fc, flen)) = fence {
            if is_fence_close(line, fc, flen) {
                fence = None;
                closed_fence_in_block = true;
            }
            continue;
        }
        if line.trim().is_empty() {
            if let Some(s) = start.take() {
                flush(&mut blocks, s, index, pure_fence);
                pure_fence = false;
                closed_fence_in_block = false;
            }
            continue;
        }
        if start.is_none() {
            start = Some(index);
            closed_fence_in_block = false;
            if let Some(open) = parse_fence_open(line) {
                fence = Some(open);
                pure_fence = true;
            } else {
                pure_fence = false;
            }
        } else if let Some(open) = parse_fence_open(line) {
            fence = Some(open);
            pure_fence = false;
        } else if closed_fence_in_block {
            pure_fence = false;
        }
    }
    if let Some(s) = start.take() {
        flush(&mut blocks, s, lines.len(), pure_fence);
    }
    blocks
}

fn is_east_asian_script(c: char) -> bool {
    matches!(
        c as u32,
        0x1100..=0x11ff
            | 0x3040..=0x30ff
            | 0x3100..=0x312f
            | 0x3130..=0x318f
            | 0x31f0..=0x31ff
            | 0x3400..=0x9fff
            | 0xac00..=0xd7af
            | 0xf900..=0xfaff
            | 0x20000..=0x323af
    )
}

pub fn needs_translation(text: &str, target_lang: &str) -> bool {
    if target_lang.to_ascii_lowercase().starts_with("english") {
        text.chars().any(is_east_asian_script)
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

fn make_sentinel(input: &str) -> (String, String) {
    let mut n = 0usize;
    loop {
        let open = format!("\u{e000}Y{n}:");
        let close = format!(":{n}Y\u{e001}");
        if !input.contains(&open) && !input.contains(&close) {
            return (open, close);
        }
        n += 1;
    }
}

fn find_temp_placeholder(text: &str, from: usize, open: &str, close: &str) -> Option<(usize, usize, usize)> {
    let rel = text[from..].find(open)?;
    let start = from + rel;
    let digits_start = start + open.len();
    let end_rel = text[digits_start..].find(close)?;
    let digits_end = digits_start + end_rel;
    let index = text[digits_start..digits_end].parse::<usize>().ok()?;
    Some((start, digits_end + close.len(), index))
}

fn expand_temp_placeholders(text: &str, values: &[String], open: &str, close: &str) -> String {
    if !text.contains(open) {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    while let Some((start, end, index)) = find_temp_placeholder(text, cursor, open, close) {
        out.push_str(&text[cursor..start]);
        if let Some(value) = values.get(index) {
            out.push_str(value);
        } else {
            out.push_str(&text[start..end]);
        }
        cursor = end;
    }
    out.push_str(&text[cursor..]);
    out
}

fn find_matching_backticks(text: &str, from: usize, tick_len: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut pos = from;
    while pos < bytes.len() {
        match bytes[pos] {
            b'\n' => return None,
            b'`' => {
                let mut run = 0usize;
                while pos + run < bytes.len() && bytes[pos + run] == b'`' {
                    run += 1;
                }
                if run == tick_len {
                    return Some(pos + run);
                }
                pos += run;
            }
            _ => pos += 1,
        }
    }
    None
}

fn find_balanced_link_end(text: &str, from: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, c) in text[from..].char_indices() {
        match c {
            '\n' => return None,
            '(' => depth += 1,
            ')' => {
                if depth == 0 {
                    return Some(from + offset);
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    None
}

fn find_tag_end(text: &str, from: usize) -> Option<usize> {
    let mut quote: Option<char> = None;
    for (offset, c) in text[from..].char_indices() {
        if c == '\n' {
            return None;
        }
        if let Some(q) = quote {
            if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == '>' {
            return Some(from + offset);
        }
    }
    None
}

pub fn mask(input: &str) -> MaskResult {
    let (sent_open, sent_close) = make_sentinel(input);
    let temp = |index: usize| format!("{sent_open}{index}{sent_close}");
    let mut raw_values: Vec<String> = Vec::new();
    let push_value = |values: &mut Vec<String>, slice: &str| -> String {
        let expanded = expand_temp_placeholders(slice, values, &sent_open, &sent_close);
        let index = values.len();
        values.push(expanded);
        temp(index)
    };

    // Fenced code blocks first (``` or ~~~), preserving blank lines inside them.
    let mut text = {
        let mut out = String::with_capacity(input.len());
        let mut fence: Option<(char, usize)> = None;
        let mut fence_buf = String::new();
        for segment in input.split_inclusive('\n') {
            let line = segment.strip_suffix('\n').unwrap_or(segment);
            if let Some((fc, flen)) = fence {
                if is_fence_close(line, fc, flen) {
                    fence_buf.push_str(line);
                    out.push_str(&push_value(&mut raw_values, &fence_buf));
                    fence_buf.clear();
                    if segment.ends_with('\n') {
                        out.push('\n');
                    }
                    fence = None;
                } else {
                    fence_buf.push_str(segment);
                }
                continue;
            }
            if let Some(open) = parse_fence_open(line) {
                fence = Some(open);
                fence_buf.clear();
                fence_buf.push_str(segment);
            } else {
                out.push_str(segment);
            }
        }
        if fence.is_some() && !fence_buf.is_empty() {
            let had_nl = fence_buf.ends_with('\n');
            if had_nl {
                fence_buf.pop();
            }
            out.push_str(&push_value(&mut raw_values, &fence_buf));
            if had_nl {
                out.push('\n');
            }
        }
        out
    };

    // Inline code spans (supporting multi-backtick runs like `` `code` ``).
    text = {
        let mut cursor = 0usize;
        let mut out = String::with_capacity(text.len());
        while let Some(open) = find_next(&text, cursor, "`") {
            out.push_str(&text[cursor..open]);
            let bytes = text.as_bytes();
            let mut tick_len = 0usize;
            while open + tick_len < bytes.len() && bytes[open + tick_len] == b'`' {
                tick_len += 1;
            }
            if let Some(close) = find_matching_backticks(&text, open + tick_len, tick_len) {
                out.push_str(&push_value(&mut raw_values, &text[open..close]));
                cursor = close;
            } else {
                out.push_str(&text[open..open + tick_len]);
                cursor = open + tick_len;
            }
        }
        out.push_str(&text[cursor..]);
        out
    };

    // Link and image targets: keep the visible text translatable, mask balanced URL targets.
    text = {
        let mut out = String::with_capacity(text.len());
        let mut cursor = 0usize;
        while let Some(open) = find_next(&text, cursor, "](") {
            let url_start = open + 2;
            match find_balanced_link_end(&text, url_start) {
                Some(close) => {
                    out.push_str(&text[cursor..url_start]);
                    out.push_str(&push_value(&mut raw_values, &text[url_start..close]));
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

    // Bare URLs: keep balanced parentheses inside URLs and leave trailing punctuation outside.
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
            let mut open_parens = 0usize;
            let mut close_parens = 0usize;
            for (offset, c) in text[start..].char_indices() {
                if text[start + offset..].starts_with(&sent_open)
                    || c.is_whitespace()
                    || matches!(c, '>' | ']')
                {
                    break;
                }
                if c == '(' {
                    open_parens += 1;
                } else if c == ')' {
                    if open_parens > close_parens {
                        close_parens += 1;
                    } else {
                        break;
                    }
                }
                end = start + offset + c.len_utf8();
            }
            while let Some(last) = text[start..end].chars().last() {
                if matches!(last, '.' | ',' | ';' | ':' | '!' | '?') {
                    end -= last.len_utf8();
                } else {
                    break;
                }
            }
            if end > start {
                out.push_str(&push_value(&mut raw_values, &text[start..end]));
                cursor = end;
            } else {
                out.push_str(&text[start..start + 1]);
                cursor = start + 1;
            }
        }
        out
    };

    // Inline HTML tags (ignoring `>` inside quoted attributes).
    text = {
        let mut cursor = 0usize;
        let mut out = String::with_capacity(text.len());
        while let Some(open) = find_next(&text, cursor, "<") {
            let bytes = text.as_bytes();
            let next = bytes.get(open + 1).copied();
            let after_slash = if matches!(next, Some(b'/')) { bytes.get(open + 2).copied() } else { next };
            let is_tag = after_slash.map(|b| b.is_ascii_alphabetic()).unwrap_or(false);
            if is_tag {
                if let Some(close) = find_tag_end(&text, open + 1) {
                    out.push_str(&text[cursor..open]);
                    out.push_str(&push_value(&mut raw_values, &text[open..=close]));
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

    // Escape any literal ⟦n⟧ already present in source text so it cannot collide with placeholders.
    if text.contains('⟦') {
        let mut cursor = 0usize;
        let mut out = String::with_capacity(text.len());
        while let Some((start, end, _)) = find_placeholder(&text, cursor) {
            out.push_str(&text[cursor..start]);
            out.push_str(&push_value(&mut raw_values, &text[start..end]));
            cursor = end;
        }
        out.push_str(&text[cursor..]);
        text = out;
    }

    if raw_values.is_empty() {
        return MaskResult {
            text,
            values: Vec::new(),
        };
    }

    // Compact sentinel markers into sequential ⟦0⟧, ⟦1⟧, ... placeholders.
    let mut values: Vec<String> = Vec::with_capacity(raw_values.len());
    let mut final_text = String::with_capacity(text.len());
    let mut cursor = 0usize;
    while let Some((start, end, raw_idx)) = find_temp_placeholder(&text, cursor, &sent_open, &sent_close) {
        final_text.push_str(&text[cursor..start]);
        let index = values.len();
        values.push(raw_values[raw_idx].clone());
        final_text.push_str(&placeholder(index));
        cursor = end;
    }
    final_text.push_str(&text[cursor..]);

    MaskResult {
        text: final_text,
        values,
    }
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
    no_include_usage: &Mutex<HashSet<String>>,
    tx: &Sender<TranslateEvent>,
    doc_id: u64,
    cancel: &AtomicBool,
    errors: &AtomicUsize,
) {
    const PLACEHOLDER_RULE: &str = "\n- Your previous attempt lost or reordered ⟦n⟧ placeholders. Copy every placeholder exactly, in its original position.";
    let masked = mask(&block.text);
    let base_system = build_system_prompt(config, &block.text);
    let mut extra_rules = String::new();
    let mut placeholder_retry_added = false;
    let usage_key = format!("{}|{}", endpoint(&config.base_url), config.model);

    let stream_with_fallback = |system: &str| {
        let include_usage = !no_include_usage
            .lock()
            .ok()
            .is_some_and(|set| set.contains(&usage_key));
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
            Err(failure) if include_usage && matches!(failure.status, Some(400 | 422)) => {
                let fallback = stream_once(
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
                );
                if fallback.is_ok() {
                    if let Ok(mut set) = no_include_usage.lock() {
                        set.insert(usage_key.clone());
                    }
                }
                fallback
            }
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
        match stream_with_fallback(&system) {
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
                    if let Ok(mut log) = audit.lock() {
                        log.record(audit_entry(
                            "ok",
                            None,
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
                if let Ok(mut log) = audit.lock() {
                    log.record(audit_entry(
                        "error",
                        Some("placeholders"),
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
                if !placeholder_retry_added {
                    extra_rules.push_str(PLACEHOLDER_RULE);
                    placeholder_retry_added = true;
                }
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

#[allow(clippy::too_many_arguments)]
pub fn spawn_translation(
    doc_id: u64,
    text: String,
    mut config: Config,
    api_key: String,
    client: reqwest::blocking::Client,
    cache: Arc<Mutex<BlockCache>>,
    audit: Arc<Mutex<AuditLog>>,
    no_include_usage: Arc<Mutex<HashSet<String>>>,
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
        let config = Arc::new(config);
        let cache = Arc::clone(&cache);
        let audit = Arc::clone(&audit);
        let no_include_usage = Arc::clone(&no_include_usage);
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
            let no_include_usage = Arc::clone(&no_include_usage);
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
                    &no_include_usage,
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
