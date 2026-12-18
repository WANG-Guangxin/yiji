# Yiji · 译记

**一个边写边译的记事本，用 Rust 原生实现。**

用中文写，按 `译`（`Ctrl+Shift+T`），右侧就会把文档逐段流式翻译出来——链接、表格不动，代码一个字节都不改。

[English](README.md)

## 为什么又造一个编辑器

因为常见的翻译工具把文档当成一整块文字。把整篇 Markdown 丢给模型，它必定丢个链接、把表格搞错行、顺手改写你的代码块。Yiji 的做法是：先按空行切段，每段单独请求，占位符校验通过后再拼回去——所以结构坏不了。改一段，只重译那一段。

Yiji 首先是个记事本：打开文件、打字、保存。没有笔记库、没有标签、没有同步、没有插件。多出来的只有右侧那条译文。

## 特性

- **真的只是记事本**——标签页、打开/保存 `.md` 与 `.txt`、字号缩放、拖放打开、命令行传入文件、会话恢复、UTF-8 且保留原换行风格。
- **按段落翻译**——文档按空行切段，每段单独请求；围栏代码块、行内代码、链接与图片地址、裸 URL、行内 HTML 标签在请求前换成 `⟦n⟧` 占位符，回来再还原，模型根本看不到它们，也就改不坏。
- **流式 + 增量**——译文按段流出，支持并发与重试；每段的缓存键包含正文 **和** 设置，改一段只重译一段，编辑停笔约 1.2 秒后自动重译。
- **自带模型**——任何 OpenAI 兼容的 `/chat/completions` 接口：OpenAI、DeepSeek、Moonshot、本地 Ollama / vLLM、自建网关。请求与回复都记在本机 AI 审计里。
- **风格、术语表、提示词**——5 个风格预设、自由额外要求、按文档生效的术语表（`原文 => 译文`）、可自行编辑的系统提示词。
- **AI 审计**——每次请求与回复都记在本机，显示每条的 token 数（优先取接口返回的 usage，缺失时显示带 `~` 的本地估算）、总 token 数，并支持删除单条记录。
- **同步滚动**——不管左右排版怎么换行，原文与译文都按段落位置双向同步。
- **中文 / 英文界面**，跟随系统语言。
- **小体积原生程序**——单个可执行文件约 6 MB，直接使用系统图形/窗口库，不打包浏览器运行时。

## 安装

预编译压缩包由 GitHub Actions 附加在 [Releases](../../releases)。**没有代码签名**，首次运行系统会拦一下。

| 平台 | 压缩包 |
|---|---|
| Windows x64 | `yiji-<version>-windows-x64.zip` |
| Linux x86_64 | `yiji-<version>-linux-x86_64.tar.gz` |
| macOS Intel | `yiji-<version>-macos-x64.tar.gz` |
| macOS Apple Silicon | `yiji-<version>-macos-arm64.tar.gz` |

压缩包旁边附 `SHA256SUMS.txt`。

## 配置

1. 按 `Ctrl+,` 打开设置。
2. **接口地址**——如 `https://api.openai.com/v1`、`https://api.deepseek.com/v1`、`http://localhost:11434/v1`（Ollama）。
3. **模型**——如 `gpt-4o-mini`、`deepseek-chat`、`qwen2.5:14b`。
4. **API Key**——存在本机密钥文件里，权限为仅所有者可读写（`0600`）。
5. 选目标语言与风格，需要时补额外要求与术语表。

改动其中任何一项都会让缓存自然失效，按 **重新翻译**（`Ctrl+Shift+R`）刷新译文栏。设置变化不会背着你偷偷重译。

## 快捷键

| 操作 | 快捷键 |
|---|---|
| 新建 / 打开 / 保存 / 另存为 | `Ctrl+N` / `Ctrl+O` / `Ctrl+S` / `Ctrl+Shift+S` |
| 关闭标签 | `Ctrl+W` |
| 译文栏 / 重新翻译 | `Ctrl+Shift+T` / `Ctrl+Shift+R` |
| AI 审计 | `Ctrl+Shift+A` |
| 设置 | `Ctrl+,` |
| 字号 | `Ctrl+=` / `Ctrl+-` / `Ctrl+0` |

macOS 上按对应键位使用 `Cmd`。

## 翻译是怎么做的

```
文档正文
  → 按空行切成段落
  → 围栏代码块、行内代码、链接/图片地址、裸 URL、行内 HTML 标签 → ⟦n⟧ 占位符
  → 每段一次流式请求，最多 4 路并发，最多 3 次尝试
  → 校验：每个占位符都恰好按序返回
  → 还原占位符
  → 按 sha256(段落 + 目标语言 + 风格 + 模型 + 术语表 + 提示词) 缓存
  → 流式推给界面
```

代码与 URL 压根不进模型，所以它改不坏。占位符对不上的段落会带着更严格的指令重试；仍然失败的段落保留原文并标记失败，不影响其他段落。

## 隐私

只把你要翻译的段落文本发出去，且只发给你自己配置的接口。没有遥测、没有账号、不检查更新。审计日志、缓存、设置和密钥都存在本机：

- Linux：`~/.config/yiji`
- Windows：`%APPDATA%\yiji`
- macOS：`~/Library/Application Support/yiji`
- 可用 `YIJI_DATA_DIR` 覆盖

## 从源码构建

需要稳定版 Rust 工具链。

Linux 构建依赖（Ubuntu/Debian）：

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

`CI` 工作流在每次推送到 `main` 和提交 PR 时，为 Linux x86_64、Windows x64、macOS Intel、macOS Apple Silicon 编译并测试压缩包，上传为工作流产物；推送 `v*` 标签时会额外把四个平台压缩包与 `SHA256SUMS.txt` 发布到 GitHub Release。

### 目录

| 路径 | 内容 |
|---|---|
| `src/main.rs` | 程序入口与窗口设置 |
| `src/app.rs`、`src/app_ui.rs`、`src/app_dialogs.rs` | egui 原生界面：标签、编辑器、译文栏、设置、审计、对话框 |
| `src/storage.rs` | 配置、API Key、会话状态、块缓存、审计日志 |
| `src/translate.rs` | 分段、占位符掩码、提示词构造、流式 HTTP 客户端、缓存与审计接入 |
| `src/translate_tests.rs` | 翻译内核单测 |
| `src/scroll.rs` | 内容锚点滚动映射及测试 |
| `.github/workflows/ci.yml` | 跨平台 GitHub Actions 构建与发布流程 |

## 已知限制

- 还没有系统原生文件对话框（目前用应用内路径浏览器；拖放和命令行路径可用）。
- 还没实现 `Ctrl+F` 查找栏。
- API Key 目前存在本机 `0600` 文件，不是系统钥匙串。
- CI 产出的是未签名独立压缩包，不是签名的安装包。
- 只实现 OpenAI 兼容聊天协议。
- 超过 5 MB 的文件直接拒绝打开，而不是慢慢卡死。
- 不是笔记管理软件：没有笔记库、标签、跨文件搜索、同步。

## 许可

[MIT](LICENSE) © 2026 wgxls
