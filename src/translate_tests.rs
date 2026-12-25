use super::*;

#[test]
fn splits_paragraphs_with_line_ranges_and_char_offsets() {
    let blocks = split_paragraphs("第一段\n\n\n第二段");
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0].text, "第一段");
    assert_eq!(blocks[0].line, 1);
    assert_eq!(blocks[0].end_line, 1);
    assert_eq!(blocks[1].line, 4);
    assert_eq!(blocks[1].end_line, 4);
    assert_eq!(blocks[1].char_start, 6);
}

#[test]
fn ignores_blank_lines_and_keeps_inner_breaks() {
    let blocks = split_paragraphs("\n\n甲\n乙\n\n丙\n\n");
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0].text, "甲\n乙");
    assert_eq!(blocks[0].line, 3);
    assert_eq!(blocks[0].end_line, 4);
    assert_eq!(blocks[1].line, 6);
}

#[test]
fn preserves_blank_lines_inside_fenced_code_blocks() {
    let src = "Intro\n\n```rust\nfn a() {}\n\nfn b() {}\n```\n\n~~~\nline 1\n\n```not-closing\nline 2\n~~~\n\nOutro";
    let blocks = split_paragraphs(src);
    assert_eq!(blocks.len(), 4);
    assert_eq!(blocks[0].text, "Intro");
    assert!(blocks[0].translatable);
    assert_eq!(blocks[1].text, "```rust\nfn a() {}\n\nfn b() {}\n```");
    assert!(!blocks[1].translatable);
    assert_eq!(blocks[2].text, "~~~\nline 1\n\n```not-closing\nline 2\n~~~");
    assert!(!blocks[2].translatable);
    assert_eq!(blocks[3].text, "Outro");
    assert!(blocks[3].translatable);

    let mixed = "说明\n```rust\nfn a() {}\n\nfn b() {}\n```";
    let mixed_blocks = split_paragraphs(mixed);
    assert_eq!(mixed_blocks.len(), 1);
    assert!(mixed_blocks[0].translatable);
    let masked = mask(&mixed_blocks[0].text);
    assert_eq!(masked.values.len(), 1);
    assert!(masked.text.starts_with("说明\n⟦0⟧"));
    assert_eq!(restore(&masked.text, &masked.values), mixed);

    let adjacent = "```\nfirst\n```\n```\nsecond\n```";
    let adjacent_blocks = split_paragraphs(adjacent);
    assert_eq!(adjacent_blocks.len(), 1);
    assert!(!adjacent_blocks[0].translatable);
}

#[test]
fn masks_edge_cases_without_colliding() {
    let src = "Use `` `code` `` see [Wiki](https://en.wikipedia.org/wiki/Rust_(programming_language)) and https://example.com. Also https://en.wikipedia.org/wiki/Rust_(programming_language), <a title=\"a>b\">x</a> and literal ⟦0⟧!";
    let masked = mask(src);
    assert!(!masked.text.contains("`code`"));
    assert!(!masked.text.contains("programming_language"));
    assert!(!masked.text.contains("https://example.com"));
    assert!(!masked.text.contains("a>b"));
    assert!(masked.text.contains("https://") == false);
    assert!(placeholders_intact(&masked.text, &masked.text));
    assert_eq!(restore(&masked.text, &masked.values), src);
}

#[test]
fn target_english_skips_non_cjk_text() {
    assert!(needs_translation("你好", "English"));
    assert!(needs_translation("こんにちは", "English"));
    assert!(needs_translation("안녕하세요", "English"));
    assert!(!needs_translation("hello", "English"));
    assert!(needs_translation("hello", "日本語"));
}

#[test]
fn masks_code_links_urls_and_tags_then_restores() {
    let src = "Use `foo` see https://example.com/a and <b>bold</b> [doc](https://x.y/z)";
    let masked = mask(src);
    assert!(!masked.text.contains("https://example.com/a"));
    assert!(!masked.text.contains("`foo`"));
    assert!(!masked.text.contains("<b>"));
    assert!(!masked.text.contains("https://x.y/z"));
    assert!(!masked.text.contains("foo"));
    let translated = masked.text.replace("Use", "使用").replace("see", "看").replace("bold", "粗体").replace("doc", "文档");
    assert!(placeholders_intact(&masked.text, &translated));
    assert_eq!(restore(&translated, &masked.values).contains("https://example.com/a"), true);
    assert_eq!(restore(&translated, &masked.values).contains("<b>"), true);
}

#[test]
fn rejects_dropped_or_reordered_placeholders() {
    let masked = "a ⟦0⟧ b ⟦1⟧";
    assert!(placeholders_intact(masked, "甲 ⟦0⟧ 乙 ⟦1⟧"));
    assert!(!placeholders_intact(masked, "甲 ⟦1⟧ 乙 ⟦0⟧"));
    assert!(!placeholders_intact(masked, "甲 ⟦0⟧ 乙"));
}

#[test]
fn prompt_resolves_placeholders_and_matching_glossary() {
    let mut config = Config::default();
    config.target_lang = "English".into();
    config.glossary = vec![GlossaryEntry {
        from: "分块".into(),
        to: "chunking".into(),
    }];
    let with_term = build_system_prompt(&config, "段落分块");
    assert!(with_term.contains("分块 => chunking"));
    assert!(with_term.contains("English"));
    assert!(!with_term.contains("{{targetLang}}"));
    let without = build_system_prompt(&config, "没有术语");
    assert!(!without.contains("chunking"));
}

#[test]
fn extracts_usage_from_openai_stream_chunk() {
    let chunk = serde_json::json!({
        "choices": [],
        "usage": {
            "prompt_tokens": 120,
            "completion_tokens": 45,
            "total_tokens": 165
        }
    });
    assert_eq!(
        extract_usage(&chunk),
        Some(TokenUsage {
            prompt_tokens: Some(120),
            completion_tokens: Some(45),
            total_tokens: 165,
            estimated: false,
        })
    );
}

#[test]
fn extracts_input_output_usage_and_derives_missing_total() {
    let chunk = serde_json::json!({
        "usage": {
            "input_tokens": 20,
            "output_tokens": 7
        }
    });
    assert_eq!(
        extract_usage(&chunk),
        Some(TokenUsage {
            prompt_tokens: Some(20),
            completion_tokens: Some(7),
            total_tokens: 27,
            estimated: false,
        })
    );
}

#[test]
fn estimates_usage_when_provider_returns_no_usage() {
    let usage = estimate_usage("system rules", "你好世界", "Hello world");
    assert!(usage.estimated);
    assert_eq!(usage.prompt_tokens, Some(7));
    assert_eq!(usage.completion_tokens, Some(3));
    assert_eq!(usage.total_tokens, 10);
}
