# Sapere

Sapere 是本地优先的个人知识库。当前阶段优先验证 EPUB 按章切分和 Markdown 预览。

## 技术栈

| 层 | 选型 |
| --- | --- |
| 桌面与后端 | Tauri 2、Rust（2024 edition），代码在 `src-tauri/` |
| 前端 | Svelte 5、SvelteKit、TypeScript、Tailwind CSS、shadcn-svelte，使用 pnpm |
| EPUB 解析 | 从 EPUB 的导航目录和阅读顺序定位原始章节，Xberg 将章节内容转换为 Markdown |
| Markdown | 前端使用 Marked + DOMPurify 渲染章节 Markdown 预览 |
| 本地书库 | SurrealDB（嵌入式 SurrealKV）存书籍与章节，图片存于书库目录 |

## 当前开发阶段

- 首页按 EPUB 自带目录提取章节，由 Xberg 逐章转换成 Markdown。原始 EPUB 的 SHA-256 是书籍 ID，重复导入会打开已有记录。Markdown 以相对路径引用书内图片。删除书籍会清理书籍记录、章节和图片目录。

## 开发命令

- `pnpm tauri dev` 启动桌面开发环境。
- 开发版数据位于项目根目录 `.sapere-dev/`，正式版数据位于 Tauri 应用本地数据目录。
- `pnpm check` 检查前端类型。
- `cargo check --locked --manifest-path src-tauri/Cargo.toml` 检查 Rust 后端。
