# Sapere

Sapere 是本地优先的个人知识库。首版支持导入 EPUB、保存可检索的正文向量，以及快速预览有原文出处的读书卡片。

## 技术栈

| 层 | 选型 |
| --- | --- |
| 桌面与后端 | Tauri 2、Rust（2024 edition），代码在 `src-tauri/` |
| 前端 | Svelte 5、SvelteKit、TypeScript、Tailwind CSS、shadcn-svelte，使用 pnpm |
| EPUB 解析 | Xberg Rust 库，通过 `office` feature 启用 EPUB 解析 |
| AI 流程 | Swiftide，启用 `gemini` feature |
| 本地存储 | SurrealDB Rust SDK，使用嵌入式 SurrealKV 持久化正文、向量和卡片 |
| 观点提炼 | Gemini 4 Hydrogen（`gemini-4-hydrogen`），默认 `medium` 思考，使用结构化输出 |
| 向量化 | Gemini Embedding 2（`gemini-embedding-2`），初始配置为 768 维和余弦距离 |

## 首版数据流

- 导入 EPUB 后按阅读顺序抽取章节和正文，为段落分配稳定的 ID，保留章节名称和段落顺序。
- 按章节提炼有原文依据的候选观点，再在全书范围内去重和精选。卡片用通俗语言解释作者的观点及其价值，保留必要的限定条件，并链接到对应段落。AI 补充的例子需要明确标识。
- 用同一批正文段落生成向量，经 Rust SDK 写入 SurrealDB。记录向量模型和维度，查询时使用同一模型和维度。卡片生成和向量入库可以独立完成。
- EPUB 和数据库保存在本机。提炼和向量化由 Rust 后端调用 Gemini API，会将处理所需的正文发送给 Google。API 密钥由后端持有，避免写入仓库或前端代码。

## 开发命令

- `pnpm tauri dev` 启动桌面开发环境。
- `pnpm check` 检查前端类型。
- `cargo check --locked --manifest-path src-tauri/Cargo.toml` 检查 Rust 后端。
