# Sapere

Sapere 是一个本地优先的个人知识库，支持 EPUB 章节切分、Markdown 预览和章节提炼。

## 启动开发版

安装 [just](https://just.systems/) 和 [SurrealDB CLI](https://surrealdb.com/docs/reference/cli/guides/install)（数据库组件 4.0.2），然后在项目根目录运行：

```sh
pnpm install
just dev
```

开发命令使用 `.sapere-dev/surrealdb` 启动本机数据库，等它就绪后启动 Sapere。按 `Ctrl+C` 退出这次开发会话。如果已经手动启动了本机数据库，直接运行 `pnpm tauri dev`。连接地址为 `ws://localhost:8000`，命名空间和数据库都是 `main`，用户名和密码都是 `root`。

需要 Rust、pnpm 和 Tauri 2 在当前操作系统上的开发依赖。章节预览可以离线使用。

## 本地书库

1. 在首页选择「导入 EPUB」，导入有文本正文、大小不超过 64 MB 的 EPUB。相同文件再次导入会打开已有书籍。
2. Sapere 在本地读取 EPUB 目录并估算字数。配置 Gemini 后，导入时只发送全书估算字数和 EPUB 目录标题及其 ID，请 Gemini 为全书选定统一的章节粒度。5,000 至 30,000 字用作参考，长章可完整保留。离线或方案无效时按原书目录切分。Xberg 将章节转换为 Markdown。
3. 每章预览显示书内图片。「查看 Markdown」可切换到源码，图片使用相对路径，例如 `assets/1.svg`。
4. 应用重启后，可从书库重新打开已导入的书。选中一本书后可删除书籍、章节及本地图片。

开发版将书籍和章节存入本地 SurrealDB 服务，图片存于项目根目录的 `.sapere-dev/books/<book_id>/assets/`。正式版使用 Tauri 的应用本地数据目录，在 macOS 上是 `~/Library/Application Support/com.echoversa.sapere/`，其中 `surrealdb/` 保存嵌入式数据库，`books/<book_id>/assets/` 保存图片。

### 开发时用 SurrealDB Studio 查看书库

在 [SurrealDB Studio 桌面版](https://surrealdb.com/studio) 使用同一套连接配置，选择 `main / main`，即可查看 `book` 和 `chapter` 表。章节摘要和要点保存在 `chapter.extraction`，书籍简介保存在 `book.summary`。

## 章节提炼

在启动 Sapere 的终端设置 `GEMINI_API_KEY`，然后运行 `just dev`。导入 EPUB 后，打开书籍并点击「提炼章节」。Sapere 通过 Rig 并发把所有待处理章节的标题和 Markdown 文本发给 Gemini 4 Hydrogen，思考档位为 Low。

Gemini 参考书名和作者，为每个正文章节提炼最多五条可独立阅读的要点，并生成忠于本章内容的中文摘要。章节摘要的提示词要求不超过 400 字，结果会完整保存。封面、前言、参考文献等标记为「非正文」。每章完成后会立即保存，遇到错误时可以继续提炼尚未处理的章节。

所有章节提炼完成后，Gemini 会根据正文的章节摘要生成书籍简介，帮助读者快速了解这本书的主题和大致内容。简介的提示词要求不超过 800 字，结果会完整保存。「全书概览」先展示简介，再按章节顺序展示要点。已提炼完且没有简介的书可以直接点击「生成简介」。

## 验证

```sh
pnpm check
pnpm build
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
```
