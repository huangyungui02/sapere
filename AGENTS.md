# Sapere

Sapere 是本地优先的个人知识库。当前支持 EPUB 章节切分、Markdown 预览、摘要和知识卡片。

## 技术栈

| 层 | 选型 |
| --- | --- |
| 桌面与后端 | Tauri 2、Rust（2024 edition），代码在 `src-tauri/` |
| 前端 | Svelte 5、SvelteKit、TypeScript、Tailwind CSS、shadcn-svelte，使用 pnpm |
| EPUB 解析 | 从 EPUB 的导航目录和阅读顺序定位原始章节，Xberg 将章节内容转换为 Markdown |
| Markdown | Marked 将 Markdown 转成 HTML，DOMPurify 清理 HTML，shadcn-svelte Typeset 负责正文排版 |
| 摘要、知识卡片与播客转录 | Rust 后端通过 `providers::gemini` 使用 Rig 调用 Gemini 的文本生成、对话、向量和模型列表接口，播客转录通过 `reqwest` 调用 Gemini 专用转录 API：摘要与知识卡片用 Gemini Helium（`gemini-helium`，思考档位 Minimal），播客转录用 Gemini Transcribe 1（`gemini-transcribe-1`，Verbatim 模式与词级时间戳，整段音频一次提交），同时用 Gemini Helium 从节目详情提取自定义词表。对话模型支持 Gemini Helium 和 Gemini 4 系列通用模型 |
| 本地书库 | SurrealDB 存书籍与章节，开发版通过 WebSocket 连接本机服务，正式版使用嵌入式 SurrealKV。图片存于书库目录 |

## 当前开发阶段

- 首页读取 EPUB 的完整目录及估算字数。配置 Gemini 后，导入时只发送全书估算字数和 EPUB 目录标题及其 ID，由它选出同一语义层级的章节 ID。程序校验并按所选条目在原书中的范围切分，离线或方案无效时沿用原书目录，由 Xberg 逐章转换成 Markdown。原始 EPUB 的 SHA-256 是书籍 ID，重复导入会打开已有记录。Markdown 以相对路径引用书内图片。删除书籍会清理书籍记录、章节和图片目录。
- 书籍按章节阅读，播客和视频可提取文字稿。摘要与知识卡片独立生成，默认均为空。用户点击「生成摘要」后，摘要保存于对应资料记录。知识卡片通过「AI 提取」或「手动添加」写入知识库，支持后续回顾、合并和主题分类。转录只保存文字稿。

## Rust 模块约定

- Rust 模块入口优先采用 `mod.rs` 风格，并遵循社区规范：`mod.rs` 保持精简，主要用于子模块声明与对外重导出，具体实现下沉至子文件；内部子模块默认收紧可见性，通过 `pub use` / `pub(crate) use` 暴露接口。

## 前端代码约定

- `src/lib/components/ui/` 存放 shadcn-svelte 组件。
- `src/routes/` 按 SvelteKit 路由组织页面。页面专用的 `.svelte` 组件、`.svelte.ts` 状态模块和 `.ts` 文件与路由文件放在同一目录。
- 同一路由组内复用的代码放在最近的共同父目录。应用布局专用的组件放在 `src/routes/` 下。
- `src/lib/` 存放跨路由组复用的代码及应用级共享状态，其中 `src/lib/components/` 存放公用组件，`src/lib/workspace/` 管理跨页面共享的数据和后台操作。公用代码不得依赖具体路由的内部模块。
- 前端代码文件长度不得超过 500 行，超过时必须拆分重构。

## UI 约定

- UI 风格保持简约、优雅、美观。
- 优先复用 shadcn-svelte 组件及其变体。页面布局、间距和响应式行为优先用 Tailwind CSS 工具类，颜色使用主题语义令牌。自定义 CSS 只用于工具类和组件难以覆盖的场景。
- 页面、列表和面板的空状态优先使用 shadcn-svelte Empty 组件，按场景提供图标、简短说明和操作入口。
- 加载和处理状态使用 Spinner 配合简短文案，状态文字和普通输入提示末尾避免添加省略号。
- Markdown 正文沿用 [shadcn-svelte Typeset](https://www.shadcn-svelte.com/docs/typeset)。样式表位于 `src/routes/typeset.css`，由 `src/routes/layout.css` 导入，正文容器使用 `typeset` 类。

## 开发命令

- `just dev` 使用 `.sapere-dev/surrealdb` 启动本地 SurrealDB，数据库就绪后启动开发版。如果数据库已在运行，可直接用 `pnpm tauri dev`。开发版固定连接 `ws://localhost:8000`，命名空间和数据库均为 `main`，用户名和密码均为 `root`。
- 使用 AI 选章、生成摘要和提取知识卡片时，在启动应用前设置 `GEMINI_API_KEY`。EPUB 导入和 Markdown 预览可离线使用。
- 开发版图片位于项目根目录 `.sapere-dev/books/`，开发数据库由本地服务管理。正式版数据库和图片位于 Tauri 应用本地数据目录。
- `pnpm check` 检查前端类型。
- `cargo check --locked --manifest-path src-tauri/Cargo.toml` 检查 Rust 后端。

## 参考文档维护

- [references/readme.md](references/readme.md) 是功能实现参考文档的索引。修改功能前查看索引，了解对应参考文档及其涵盖范围。
- 参考文档聚焦功能的核心设计、业务规则和主要流程，保留理解设计所需的关键数据结构与代码入口。具体模型、接口参数和界面组件等实现细节以代码为准。仅在核心设计或流程发生变化时同步更新相关 `references/` 文档。
- 新增、移动或删除参考文档时，同步更新 `references/readme.md`。
