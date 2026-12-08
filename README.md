# Sapere

Sapere 是一个本地优先的个人知识库。当前开发阶段先验证 EPUB 的章节切分与 Markdown 输出。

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

## 验证

```sh
pnpm check
pnpm build
cargo test --locked --manifest-path src-tauri/Cargo.toml --lib
```

实施与验收见 [plan.md](plan.md)。
