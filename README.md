# Sapere

Sapere 是一个本地优先的个人知识库，支持 EPUB 章节切分、Markdown 预览和章节提炼。

## 启动

```sh
pnpm install
pnpm tauri dev
```

需要 Rust、pnpm 和 Tauri 2 在当前操作系统上的开发依赖。章节预览可以离线使用。

## 本地书库

1. 在首页选择「导入 EPUB」，导入有文本正文、大小不超过 64 MB 的 EPUB。相同文件再次导入会打开已有书籍。
2. Sapere 按 EPUB 自带目录提取章节，再用 Xberg 逐章生成 Markdown。缺少可用目录时提示无法提取章节。
3. 每章预览显示书内图片。「查看 Markdown」可切换到源码，图片使用相对路径，例如 `assets/1.svg`。
4. 应用重启后，可从书库重新打开已导入的书。选中一本书后可删除书籍、章节及本地图片。

`pnpm tauri dev` 使用项目根目录的 `.sapere-dev/`，该目录已被 Git 忽略。正式版使用 Tauri 的应用本地数据目录，在 macOS 上是 `~/Library/Application Support/com.echoversa.sapere/`。两处目录内均使用 `surrealdb/` 存书籍和章节，使用 `books/<book_id>/assets/` 存图片。

## 章节提炼

在启动 Sapere 的终端设置 `GEMINI_API_KEY`，然后运行 `pnpm tauri dev`。导入 EPUB 后，打开书籍并点击「提炼章节」。Sapere 通过 Rig 并发把所有待处理章节的标题和 Markdown 文本发给 Gemini 4 Hydrogen，思考档位为 Low。

每章选出最多三条对读者最有价值的核心表达。每条用一两句可以独立阅读的话表达，保留理解原意所需的背景、术语和条件。摘要独立生成，提示词要求不超过 300 字，模型返回的摘要会完整保存，供后续向量检索和全书概括使用。「全书要点」按章节顺序展示所有要点，点击章节名可回到原文并展开「章节摘要」。封面、前言、参考文献等会标记为「非正文」。每章完成后会立即保存到本地书库，遇到错误时可以继续提炼尚未处理的章节。

## 验证

```sh
pnpm check
pnpm build
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
```
