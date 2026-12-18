# Sapere

Sapere 是本地优先的个人知识库。当前支持 EPUB 章节切分、Markdown 预览和章节提炼。

## 技术栈

| 层 | 选型 |
| --- | --- |
| 桌面与后端 | Tauri 2、Rust（2024 edition），代码在 `src-tauri/` |
| 前端 | Svelte 5、SvelteKit、TypeScript、Tailwind CSS、shadcn-svelte，使用 pnpm |
| EPUB 解析 | 从 EPUB 的导航目录和阅读顺序定位原始章节，Xberg 将章节内容转换为 Markdown |
| Markdown | Marked 将 Markdown 转成 HTML，DOMPurify 清理 HTML，shadcn-svelte Typeset 负责正文排版 |
| 章节提炼与播客转录 | Rust 后端通过 `providers::gemini`（`reqwest`）直接调用 Gemini API：章节提炼用 Gemini 4 Hydrogen（`gemini-4-hydrogen`，思考档位 Low），播客转录用 Gemini 3 Flash（`gemini-3-flash-preview`，思考档位 Minimal） |
| 本地书库 | SurrealDB 存书籍与章节，开发版通过 WebSocket 连接本机服务，正式版使用嵌入式 SurrealKV。图片存于书库目录 |

## 当前开发阶段

- 首页读取 EPUB 的完整目录及估算字数。配置 Gemini 后，导入时只发送全书估算字数和 EPUB 目录标题及其 ID，由它选出同一语义层级的章节 ID。程序校验并按所选条目在原书中的范围切分，离线或方案无效时沿用原书目录，由 Xberg 逐章转换成 Markdown。原始 EPUB 的 SHA-256 是书籍 ID，重复导入会打开已有记录。Markdown 以相对路径引用书内图片。删除书籍会清理书籍记录、章节和图片目录。
- 点击「提炼章节」后，应用并发发送待处理章节的标题、Markdown 文本及书名和作者。正文摘要的提示词要求不超过 400 字，封面、前言、参考文献等标记为「非正文」。每章结果立即保存。章节提炼完成后，根据正文摘要生成书籍简介，提示词要求不超过 800 字，结果完整存入 `book.summary`。

## Rust 模块约定

- Rust 模块入口优先采用 `mod.rs` 风格。

## 前端代码约定

- `src/lib/components/ui/` 存放 shadcn-svelte 组件。
- `src/lib/components/` 存放跨功能复用的公用组件。
- `src/lib/features/<feature>/` 按功能组织目录（例如 `src/lib/features/point-review/`），可存放仅属于该功能的 `.svelte` 组件、`.svelte.ts` 状态模块及 `.ts` 文件。
- 前端代码文件长度不得超过 500 行，超过时必须拆分重构。

## UI 约定

- UI 风格保持简约、优雅、美观。
- 优先复用 shadcn-svelte 组件及其变体。页面布局、间距和响应式行为优先用 Tailwind CSS 工具类，颜色使用主题语义令牌。自定义 CSS 只用于工具类和组件难以覆盖的场景。
- Markdown 正文沿用 [shadcn-svelte Typeset](https://www.shadcn-svelte.com/docs/typeset)。样式表位于 `src/routes/typeset.css`，由 `src/routes/layout.css` 导入，正文容器使用 `typeset` 类。

## 开发命令

- `just dev` 使用 `.sapere-dev/surrealdb` 启动本地 SurrealDB，数据库就绪后启动开发版。如果数据库已在运行，可直接用 `pnpm tauri dev`。开发版固定连接 `ws://localhost:8000`，命名空间和数据库均为 `main`，用户名和密码均为 `root`。
- 使用 AI 选章和章节提炼时，在启动应用前设置 `GEMINI_API_KEY`。EPUB 导入和 Markdown 预览可离线使用。
- 开发版图片位于项目根目录 `.sapere-dev/books/`，开发数据库由本地服务管理。正式版数据库和图片位于 Tauri 应用本地数据目录。
- `pnpm check` 检查前端类型。
- `cargo check --locked --manifest-path src-tauri/Cargo.toml` 检查 Rust 后端。
