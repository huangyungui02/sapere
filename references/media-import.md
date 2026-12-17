# 播客与视频导入

在资料库粘贴小宇宙单集或 YouTube 视频链接。Sapere 保存元数据并打开该条内容，播放时从原平台加载媒体。左侧列表显示该节目或频道已导入的内容。

## 小宇宙播客

- 从单集页面读取节目、单集信息和音频地址，在同一事务中保存 `podcast` 和 `episode`。按单集 ID 去重，重复添加会直接打开已有单集。
- 点击「提取文字稿」后，按需临时下载音频、分段交给 Gemini 转录，并保存带时间戳的文字稿。提炼时复用已有文字稿，生成并保存摘要和认知要点。

## YouTube 视频

- 从视频页面读取标题、简介和频道 ID。识别出频道 ID 后才保存 `youtube_video`，并关联到 `youtube_channel`。按视频 ID 去重，重复添加直接打开已有视频。
- 首页按频道展示。缺少头像时从公开频道页后台补取，并保存头像地址。
- 点击「提取文字稿」后读取 YouTube 已提供的文字稿，并保存带时间戳的片段供 AI 对话使用。

[播客导入与提炼](../src-tauri/src/database/podcasts.rs) · [视频导入](../src-tauri/src/database/youtube.rs) · [YouTube 文字稿读取](../src-tauri/src/youtube/transcript.rs)
