# Sapere

Sapere 是一个本地优先的个人知识库，支持 EPUB 章节切分、Markdown 预览与章节提炼，以及小宇宙播客收听与 AI 转录。

## 启动开发版

安装 [just](https://just.systems/) 和 [SurrealDB CLI](https://surrealdb.com/docs/reference/cli/guides/install)（数据库组件 4.1.0），然后在项目根目录运行：

```sh
pnpm install
just dev
```

开发命令使用 `.sapere-dev/surrealdb` 启动本机数据库，等它就绪后启动 Sapere。按 `Ctrl+C` 退出这次开发会话。如果已经手动启动了本机数据库，直接运行 `pnpm tauri dev`。连接地址为 `ws://localhost:8000`，命名空间和数据库都是 `main`，用户名和密码都是 `root`。

需要 Rust、pnpm 和 Tauri 2 在当前操作系统上的开发依赖。EPUB 章节预览可以离线使用；AI 选章、章节提炼和播客转录需要在启动前配置 `GEMINI_API_KEY`。

## 本地书库（EPUB）

1. 在首页选择「导入 EPUB」，导入有文本正文、大小不超过 64 MB 的 EPUB。相同文件再次导入会打开已有书籍。
2. Sapere 在本地读取 EPUB 目录并估算字数。配置 Gemini 后，导入时只发送全书估算字数和 EPUB 目录标题及其 ID，请 Gemini 为全书选定统一的章节粒度。5,000 至 30,000 字用作参考，长章可完整保留。离线或方案无效时按原书目录切分。Xberg 将章节转换为 Markdown。
3. 每章预览显示书内图片。「查看 Markdown」可切换到源码，图片使用相对路径，例如 `assets/1.svg`。
4. 应用重启后，可从书库重新打开已导入的书。选中一本书后可删除书籍、章节及本地图片。

开发版将书籍、章节和播客元数据存入本地 SurrealDB 服务，书籍图片存于项目根目录的 `.sapere-dev/books/<book_id>/assets/`。正式版使用 Tauri 的应用本地数据目录，在 macOS 上是 `~/Library/Application Support/com.echoversa.sapere/`，其中 `surrealdb/` 保存嵌入式数据库，`books/<book_id>/assets/` 保存图片。

### 章节提炼

在启动 Sapere 的终端设置 `GEMINI_API_KEY`，然后运行 `just dev`。导入 EPUB 后，打开书籍并点击「提炼章节」。Sapere 通过内置 Gemini 客户端（`providers::gemini`）并发把所有待处理章节的标题和 Markdown 文本发给 Gemini 4 Hydrogen（`gemini-4-hydrogen`，思考档位为 Low）。

Gemini 参考书名和作者，为每个正文章节提炼最多五条可独立阅读的要点，并生成忠于本章内容的中文摘要（提示词要求不超过 300 字）。封面、前言、参考文献等标记为「非正文」。每章完成后会立即保存，遇到错误时可以继续提炼尚未处理的章节。

所有章节提炼完成后，Gemini 会根据正文的章节摘要生成书籍简介（提示词要求不超过 800 字），结果完整存入 `book.summary`。「全书概览」先展示简介，再按章节顺序展示要点。已提炼完且没有简介的书可以直接点击「生成简介」。

## 小宇宙播客与转录

1. 点击「添加播客」并粘贴小宇宙公开单集链接（`/episode/…`），Sapere 会解析单集标题、主播、节目名、简介与原始音频链接并存入书库，页面直接在线播放，不在本地持久化大体积音频文件。
2. 点击「转录播客」后，后端会将音频流式下载到系统匿名临时文件，同时用 Gemini 4 Hydrogen 从节目标题和详情提取人名、机构名与专业术语。通过 Gemini Files API 上传完整原始音频，将词表作为 `custom_vocabulary` 传给 Gemini Transcribe 1（`gemini-transcribe-1`，Verbatim 模式与词级时间戳），在后台生成逐字稿。词表提取失败时直接转录。
3. 转录完成后按词级时间戳、句末标点和停顿将原文划分为段落，将完整逐字稿存入 `episode.transcript`，并自动清理所有本地匿名临时文件与 Gemini 远端临时文件。
4. 转录完成后，宽屏下会在播客页面右侧独立分栏展示转录文本，支持独立滚动与一键复制。

### 开发时用 SurrealDB Studio 查看书库

在 [SurrealDB Studio 桌面版](https://surrealdb.com/studio) 使用同一套连接配置，选择 `main / main`，即可查看 `book`、`chapter` 和 `podcast` 表。章节摘要和要点保存在 `chapter.extraction`，书籍简介保存在 `book.summary`，播客逐字稿保存在 `episode.transcript`。

## 后端模块结构（`src-tauri/src/`）

- `lib.rs` / `commands.rs`：Tauri 应用初始化与前后端命令入口
- `providers/gemini.rs`：统一的 Gemini REST 客户端（结构化 JSON 输出、Files API 上传与音频转录）
- `database/`：SurrealDB 连接与领域持久化（`mod.rs`、`books.rs`、`podcasts.rs`）
- `epub/`：EPUB 目录解析（`toc.rs`）、章节切分与转换（`chapters.rs`）、AI 分析（`analysis.rs`）
- `podcast/`：小宇宙单集抓取与下载（`xiaoyuzhou.rs`）、完整音频转录与文字稿分段（`transcribe.rs`）

## 验证

```sh
pnpm check
pnpm build
cargo check --locked --manifest-path src-tauri/Cargo.toml
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
```
