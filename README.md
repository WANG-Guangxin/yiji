# Yiji · 译记

**A notepad that translates as you write — built in Rust.**

Write in Chinese, press `译` (`Ctrl+Shift+T`), and the document streams back translated in the right pane, paragraph by paragraph, with links, tables and code left intact.

[中文说明](README.zh-CN.md)

## Why another editor?

Translation tools usually treat a document as one big lump of text. Send a whole Markdown file to a model and it will drop a link, break a table, or rewrite your code block. Yiji splits the document into blocks, sends each block on its own, and puts the pieces back together only after checking that nothing was lost. Edit one paragraph and only that paragraph is translated again.

Yiji is a notepad first: it opens a file, it lets you type, it saves. No note library, no tags, no sync, no plugin system. The only extra is the translation pane.

## Features

- **A real notepad** — tabs, open/save `.md` and `.txt`, font zoom, drag-and-drop files, CLI file argument, session restore, UTF-8 with the original line endings preserved.
- **Paragraph-level translation** — the document is split at blank lines and every paragraph is its own request. Fenced code, inline code, link and image URLs, bare URLs and HTML tags are swapped for `⟦n⟧` placeholders before the request and restored afterwards, so the model never sees them and cannot break them.
- **Streaming and incremental** — blocks stream into the pane as they arrive, with concurrency and retries. Every block is cached by a hash of its text *and* the settings; editing one paragraph only re-requests that paragraph. Edits trigger an automatic re-translation after a short pause.
- **Bring your own model** — any OpenAI-compatible `/chat/completions` endpoint: OpenAI, DeepSeek, Moonshot, a local Ollama or vLLM, or your own gateway. Conversation requests and responses are recorded locally in the AI audit log.
- **Styles, glossary, prompt** — five style presets, free-form extra instructions, a per-document glossary (`source => target`), and a fully editable system prompt.
- **AI audit log** — every request and response is recorded on your machine, with per-request token counts (provider usage, or a local estimate marked `~`), total token count, and one-click deletion of individual entries.
- **Synced scrolling** — the editor and translation pane stay aligned paragraph by paragraph even when their layouts differ, in both directions.
- **Chinese and English UI**, following the system language.
- **Small native binary** — a single executable around 6 MB, using native OS graphics/windowing libraries instead of a bundled browser runtime.

## Install

Prebuilt archives are attached to [Releases](../../releases) by GitHub Actions. The binaries are **not code-signed**, so expect a warning from the OS on first launch.

| Platform | Archive |
|---|---|
| Windows x64 | `yiji-<version>-windows-x64.zip` |
| Linux x86_64 | `yiji-<version>-linux-x86_64.tar.gz` |
| macOS Intel | `yiji-<version>-macos-x64.tar.gz` |
| macOS Apple Silicon | `yiji-<version>-macos-arm64.tar.gz` |

`SHA256SUMS.txt` is published next to the archives.

## Configure

1. Press `Ctrl+,` (Settings).
2. **Endpoint** — e.g. `https://api.openai.com/v1`, `https://api.deepseek.com/v1`, `http://localhost:11434/v1` (Ollama).
3. **Model** — e.g. `gpt-4o-mini`, `deepseek-chat`, `qwen2.5:14b`.
4. **API Key** — stored in a local key file with owner-only permissions (`0600`).
5. Pick a target language and a style, optionally add instructions and a glossary.

Changing any of these invalidates the cache, so press **Translate again / 重新翻译** (`Ctrl+Shift+R`) to refresh the pane. Nothing is retranslated behind your back when settings change.

## Shortcuts

| Action | Shortcut |
|---|---|
| New / Open / Save / Save As | `Ctrl+N` / `Ctrl+O` / `Ctrl+S` / `Ctrl+Shift+S` |
| Close tab | `Ctrl+W` |
| Translate pane / Translate again | `Ctrl+Shift+T` / `Ctrl+Shift+R` |
| AI audit | `Ctrl+Shift+A` |
| Settings | `Ctrl+,` |
| Font size | `Ctrl+=` / `Ctrl+-` / `Ctrl+0` |

On macOS use `Cmd` instead of `Ctrl` where applicable.

## How translation works

```
document text
  → split into paragraphs at blank lines
  → fenced code, inline code, link/image URLs, bare URLs, HTML tags → ⟦n⟧ placeholders
  → one streaming request per paragraph, up to 4 in parallel, 3 attempts
  → validate: every placeholder returned exactly once, in order
  → restore the placeholders
  → cache by sha256(paragraph + target language + style + model + glossary + prompt)
  → stream into the pane
```

Because code and URLs never reach the model, it cannot mangle them. A paragraph whose placeholders come back wrong is retried with a stricter instruction; if it still fails, that paragraph keeps its source text and is marked as failed — the rest of the document is unaffected.

## Privacy

Only the text of the blocks you ask to translate is sent, and only to the endpoint you configured. There is no telemetry, no account, no update check. The audit log, cache, settings and key stay on your machine:

- Linux: `~/.config/yiji`
- Windows: `%APPDATA%\yiji`
- macOS: `~/Library/Application Support/yiji`
- Override with `YIJI_DATA_DIR`

## Build from source

Requires a stable Rust toolchain.

Linux build dependencies (Ubuntu/Debian):

```bash
sudo apt-get install build-essential pkg-config \
  libx11-dev libxkbcommon-dev libxkbcommon-x11-dev \
  libgl1-mesa-dev libegl1-mesa-dev libwayland-dev \
  libxcb1-dev libxi-dev libxcursor-dev libxrandr-dev \
  libxext-dev libxrender-dev libfontconfig1-dev
```

```bash
cargo test --locked
cargo build --locked --release
./target/release/yiji path/to/note.md
```

### GitHub Actions

The `CI` workflow builds and tests archives for Linux x86_64, Windows x64, macOS Intel and macOS Apple Silicon on every push to `main` and pull request, and uploads them as workflow artifacts. Pushing a `v*` tag also publishes the four archives with `SHA256SUMS.txt` to a GitHub release.

### Layout

| Path | Contents |
|---|---|
| `src/main.rs` | App entry point and window setup |
| `src/app.rs`, `src/app_ui.rs`, `src/app_dialogs.rs` | Native egui application: tabs, editor, translation pane, settings, audit, dialogs |
| `src/storage.rs` | Config, API key, session state, block cache, audit log |
| `src/translate.rs` | Paragraph splitting, placeholder masking, prompt building, streaming HTTP client, cache and audit integration |
| `src/translate_tests.rs` | Translation kernel unit tests |
| `src/scroll.rs` | Content-anchored scroll mapping and tests |
| `.github/workflows/ci.yml` | Cross-platform GitHub Actions build and release workflow |

## Known limitations

- No OS-native file dialogs yet (uses an in-app path browser; drag-and-drop and CLI paths work).
- Ctrl+F find bar is not implemented yet.
- API key is stored as a local `0600` file, not in an OS keychain.
- CI produces unsigned standalone archives, not signed installers/packages.
- Only the OpenAI-compatible chat protocol is implemented.
- Files above 5 MB are refused rather than opened slowly.
- Not a note manager: no library, tags, search across files, or sync.

## License

[MIT](LICENSE) © 2026 wgxls
