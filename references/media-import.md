# 播客与视频导入

资料库按书籍、播客、视频三个区块纵向排列，空区块使用 Empty 组件提供对应的添加入口。点击「添加播客」或「添加视频」，粘贴小宇宙单集或 YouTube 视频链接，再点击「添加到资料库」。提交时按钮使用 Spinner 配合「正在添加到资料库」文案。Sapere 保存元数据并打开该条内容，播放时从原平台加载媒体。资料库按节目或频道展示，阅读器左侧列出该节目或频道已导入的内容。

## 小宇宙播客

- 从单集页面读取节目、单集信息和音频地址，在同一事务中保存 `podcast` 和 `episode`。按单集 ID 去重，重复添加会直接打开已有单集。
- 点击「提取文字稿」后，将完整音频流式下载到系统匿名临时文件，同时用 Gemini Helium（`gemini-helium`，Minimal）从单集标题、节目名、主播和详情提取专有名词及领域术语。词表去重，最多保留 1000 项，提取失败时使用空词表继续转录。
- 通过 Gemini Files API 上传完整音频，等待文件就绪后一次提交 Gemini Transcribe 1（`gemini-transcribe-1`）后台转录任务，使用 Verbatim 模式、词级时间戳和可用的 `custom_vocabulary`。轮询任务状态并读取转录结果，按词级时间戳、句末标点和停顿在本地划分段落。清理临时音频文件，并在任务结束后尝试删除 Gemini 远端文件。
- 转录结果保存为 `episode.transcript`，每个片段包含 `start_secs` 和 `text`。已有非空文字稿时直接复用。阅读器的文字稿面板支持点击时间戳定位音频。

## YouTube 视频

- 从视频页面读取标题、简介和频道 ID。识别出频道 ID 后才保存 `youtube_video`，并关联到 `youtube_channel`。按视频 ID 去重，重复添加直接打开已有视频。
- 首页按频道展示。缺少头像时从公开频道页后台补取，并保存头像地址。
- 点击「提取文字稿」后，通过临时隐藏的 Webview 读取 YouTube 页面上的公开文字稿，将带时间戳的片段保存为 `youtube_video.transcript`。已有非空文字稿时直接复用。视频没有公开文字稿时显示相应的空状态，允许用户重新检查。

## 摘要、知识卡片与 AI 对话

- 导入后的摘要与文字稿默认均为空。提取文字稿只保存文字稿。
- 文字稿就绪后，可独立点击「生成摘要」或「AI 提取」。两项任务分别使用 Gemini Helium（Minimal），摘要以 Markdown 保存在对应资料的 `summary` 字段，知识卡片保存在 `point` 表并进入「待回顾」。已有摘要时直接复用。
- 支持手动添加知识卡片，手动添加的卡片直接进入「已沉淀」，即使资料尚无文字稿也可以添加。
- AI 对话需要非空文字稿，默认使用 Gemini Helium（Minimal），可选择 API 返回的 Gemini 4 系列通用对话模型及其支持的思考档位。此前保存的模型若不可用，自动选用列表首个可用模型。聊天记录保存在对应资料的 `chat_messages` 字段。知识卡片的回顾、合并和删除参见[知识卡片回顾与合并](point-merging.md)。

## 删除资料

- 删除单集时同步删除其文字稿、摘要及资料对话记录，最后一期删除后移除所属节目。删除整个节目时处理所有已导入的单集，删除视频时处理该视频的资料记录。
- 用户选择「保留所有」「保留已沉淀」或「全部删除」知识卡片。保留下来的卡片保存来源元数据快照，相关主题的向量汇总随实际成员变化更新。

## 代码位置

- [播客导入、转录与删除](../src-tauri/src/database/podcasts.rs)、[词表提取与文字稿分段](../src-tauri/src/podcast/transcribe.rs)、[Gemini 转录接口](../src-tauri/src/providers/gemini/transcription.rs)
- [视频导入与删除](../src-tauri/src/database/youtube.rs)、[YouTube 文字稿读取](../src-tauri/src/youtube/transcript.rs)
- [摘要与知识卡片生成](../src-tauri/src/database/content_annotations.rs)、[资料对话](../src-tauri/src/database/content_chat.rs)
- [资料库界面](../src/routes/%28workspace%29/+page.svelte)、[阅读器面板](../src/routes/%28reader%29/reader-panel.svelte)
