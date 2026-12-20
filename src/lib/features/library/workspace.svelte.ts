import { goto } from "$app/navigation";
import { page } from "$app/state";
import { openReview } from "#lib/features/point-review/review-navigation.js";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import type { DeleteTarget } from "#lib/components/delete-confirm-dialog.svelte";
import type {
  Book,
  BookPreview,
  ContentChatSource,
  ReaderAnnotations,
  ClassificationResult,
  GeminiModelInfo,
  PodcastExtractProgress,
  PodcastItem,
  PodcastMetadata,
  PointChanges,
  PointItem,
  PointRetention,
  SettingsView,
  Topic,
  YoutubeVideo,
} from "#lib/types.js";

export class LibraryWorkspace {
  books = $state.raw<Book[]>([]);
  podcasts = $state.raw<PodcastMetadata[]>([]);
  videos = $state.raw<YoutubeVideo[]>([]);
  points = $state.raw<PointItem[]>([]);
  topics = $state.raw<Topic[]>([]);
  classificationProgress = $state<string | null>(null);
  classificationResult = $state("");
  private pointRefresh = 0;
  private pointRefreshPending = false;
  settings = $state.raw<SettingsView | null>(null);
  geminiModels = $state.raw<GeminiModelInfo[]>([]);
  preview = $state.raw<BookPreview | null>(null);
  podcast = $state.raw<PodcastItem | null>(null);
  video = $state.raw<YoutubeVideo | null>(null);
  selectedChapter = $state(0);
  pending = $state<string | null>(null);
  notice = $state("");
  private youtubeAvatarLookups = new Set<string>();

  channelVideos = $derived.by(() => {
    const current = this.video;
    if (!current) return [];
    const videos = this.videos.filter((video) => video.channel_id === current.channel_id);
    return videos.some((video) => video.video_id === current.video_id) ? videos : [...videos, current];
  });

  pendingPointCount = $derived(
    this.points.reduce(
      (count, item) => count + (item.status === "pending" && !item.merged_into ? 1 : 0),
      0,
    ),
  );
  busy = $derived(this.pending !== null);

  init() {
    if (!isTauri()) return;
    void this.run("正在打开资料库…", async () => {
      await Promise.all([
        this.refreshBooks(),
        this.refreshPodcasts(),
        this.refreshVideos(),
        this.refreshPoints(),
        this.refreshSettings(),
      ]);
    });
    void this.refreshGeminiModels();
  }

  async refreshBooks() {
    this.books = await invoke<Book[]>("list_books");
  }

  async refreshPodcasts() {
    this.podcasts = await invoke<PodcastMetadata[]>("list_podcasts");
  }

  async refreshVideos() {
    this.videos = await invoke<YoutubeVideo[]>("list_youtube_videos");
    void this.fillYoutubeChannelAvatars(this.videos);
  }

  private async fillYoutubeChannelAvatars(videos: YoutubeVideo[]) {
    for (const { channel_id: channelId, channel_avatar_url: avatarUrl } of videos) {
      if (avatarUrl || this.youtubeAvatarLookups.has(channelId)) continue;
      this.youtubeAvatarLookups.add(channelId);
      const url = await invoke<string | null>("youtube_channel_avatar", { channelId }).catch(() => null);
      if (!url) continue;
      this.videos = this.videos.map((video) =>
        video.channel_id === channelId ? { ...video, channel_avatar_url: url } : video,
      );
    }
  }

  async refreshPoints() {
    const request = ++this.pointRefresh;
    this.pointRefreshPending = true;
    try {
      const [points, topics] = await Promise.all([
        invoke<PointItem[]>("list_points"),
        invoke<Topic[]>("list_topics"),
      ]);
      if (request !== this.pointRefresh) return;
      this.points = points;
      this.topics = topics;
    } finally {
      if (request === this.pointRefresh) this.pointRefreshPending = false;
    }
  }

  async classifyPoints() {
    if (this.classificationProgress !== null) return;
    this.classificationProgress = "正在分析知识主题…";
    this.classificationResult = "";
    const onProgress = new Channel<string>();
    onProgress.onmessage = (message) => {
      if (this.classificationProgress !== null) this.classificationProgress = message;
    };
    try {
      const result = await invoke<ClassificationResult>("classify_points", { onProgress });
      this.classificationResult = result.up_to_date ? "知识分类已是最新" : "";
      await this.refreshPoints().catch(() => this.refreshPoints());
    } catch (error) {
      this.notice = String(error);
    } finally {
      this.classificationProgress = null;
    }
  }

  private refreshChangedPoints(refreshTopics = false) {
    if (refreshTopics || this.pointRefreshPending) {
      void this.refreshPoints().catch((error) => { this.notice = String(error); });
    }
  }

  async refreshSettings() {
    this.settings = await invoke<SettingsView>("get_settings");
  }

  async refreshGeminiModels() {
    if (!isTauri()) return;
    try {
      this.geminiModels = await invoke<GeminiModelInfo[]>("list_gemini_models");
    } catch {
      this.geminiModels = [];
    }
  }

  async loadYoutube(source: { url: string } | { videoId: string }) {
    if (!isTauri()) {
      this.notice = "请在 Sapere 桌面应用中添加 YouTube 视频。";
      return;
    }
    if ("videoId" in source) {
      await goto(`/videos/${encodeURIComponent(source.videoId)}`);
      return;
    }
    let videoId = "";
    if (await this.run("正在读取 YouTube 视频…", async () => {
      const video = await invoke<YoutubeVideo>("import_youtube_video", source);
      videoId = video.video_id;
      await this.refreshVideos();
    })) await goto(`/videos/${encodeURIComponent(videoId)}`);
  }

  async loadYoutubePlayer(videoId: string) {
    let url: string | null = null;
    await this.run("正在加载 YouTube 播放器…", async () => {
      url = await invoke<string>("youtube_player_url", { videoId });
    });
    return url;
  }

  async extractYoutubeTranscript(videoId: string) {
    await this.run("正在读取 YouTube 文字稿…", async () => {
      const updated = await invoke<YoutubeVideo>("extract_youtube_transcript", { videoId });
      if (this.video?.video_id === videoId) this.video = updated;
    });
  }

  async saveApiKey(apiKey: string) {
    if (!isTauri()) {
      this.notice = "请在 Sapere 桌面应用中修改设置。";
      return false;
    }
    const saved = await this.run(apiKey ? "正在保存设置…" : "正在清除已保存的 API Key…", async () => {
      this.settings = await invoke<SettingsView>("save_gemini_api_key", { apiKey });
    });

    if (saved) void this.refreshGeminiModels();
    return saved;
  }

  async loadPodcast(source: { url: string } | { podcastId: string } | { episodeId: string }) {
    if (!isTauri()) {
      this.notice = "请在 Sapere 桌面应用中添加播客。";
      return;
    }
    if ("episodeId" in source) {
      await goto(`/podcasts/${encodeURIComponent(source.episodeId)}`);
      return;
    }
    const importing = "url" in source;
    let episodeId = "";
    if (await this.run(importing ? "正在读取小宇宙单集…" : "正在打开播客…", async () => {
      const episode = await invoke<PodcastItem>(importing ? "import_podcast" : "open_podcast", source);
      episodeId = episode.episode_id;
      if (importing) await this.refreshPodcasts();
    })) await goto(`/podcasts/${encodeURIComponent(episodeId)}`);
  }

  async extractPodcast(episode: PodcastItem) {
    await this.run("正在准备提取文字稿…", async () => {
      const progress = new Channel<PodcastExtractProgress>((update) => {
        if (update.stage === "downloading") {
          const downloaded = (update.bytes / 1_000_000).toFixed(1);
          const size = update.total
            ? `${downloaded} / ${(update.total / 1_000_000).toFixed(1)} MB`
            : `${downloaded} MB`;
          this.pending = `正在下载播客音频… ${size}`;
        } else if (update.stage === "splitting") {
          this.pending = `正在切分音频（已切分 ${update.chunks} 段）…`;
        } else if (update.stage === "transcribing") {
          this.pending = `正在转录播客（已完成 ${update.completed}/${update.total} 段）…`;
        }
      });
      try {
        const updated = await invoke<PodcastItem>("extract_podcast", {
          episodeId: episode.episode_id,
          progress,
        });
        this.showPodcast(updated);
      } catch (error) {
        const refreshed = await invoke<PodcastItem>("open_episode", {
          episodeId: episode.episode_id,
        }).catch(() => null);
        if (refreshed) this.showPodcast(refreshed);
        throw error;
      }
    });
  }

  showPodcast(episode: PodcastItem) {
    this.podcast = episode;
    this.video = null;
    this.preview = null;
    this.selectedChapter = 0;
  }

  showBook(book: BookPreview, chapter: number) {
    this.podcast = null;
    this.video = null;
    if (this.preview?.book_id !== book.book_id) this.preview = book;
    this.selectedChapter = chapter;
  }

  showVideo(video: YoutubeVideo) {
    this.video = video;
    this.podcast = null;
    this.preview = null;
    this.selectedChapter = 0;
  }

  async importEpub(file: File) {
    if (this.pending !== null) return;
    if (!/\.epub$/i.test(file.name) || file.size === 0 || file.size > 64 * 1024 * 1024) {
      this.notice = "请选择不超过 64 MB 的 EPUB 文件。";
      return;
    }
    if (!isTauri()) {
      this.notice = "请在 Sapere 桌面应用中打开 EPUB。";
      return;
    }
    let bookId = "";
    if (await this.run("正在导入 EPUB…", async () => {
      const book = await invoke<BookPreview>("import_epub", await file.arrayBuffer(), {
        headers: { "x-epub-filename": encodeURIComponent(file.name) },
      });
      bookId = book.book_id;
      await this.refreshBooks();
    })) await goto(`/books/${encodeURIComponent(bookId)}`);
  }

  handlePointUpdated(updated: PointItem) {
    const previous = this.points.find((point) => point.point_id === updated.point_id);
    const changedStatus = previous?.status !== updated.status;
    this.points = this.points.map((point) =>
      point.point_id === updated.point_id ? (changedStatus ? updated : { ...updated, topic_id: point.topic_id }) : point,
    );
    this.refreshChangedPoints(changedStatus && !this.busy);
  }

  handlePointsChanged({ deleted_ids, updated }: PointChanges) {
    const deletedIds = new Set(deleted_ids);
    const updates = new Map(updated.map((point) => [point.point_id, point]));
    const retained = this.points.flatMap((point) => {
      if (deletedIds.has(point.point_id)) return [];
      const update = updates.get(point.point_id);
      updates.delete(point.point_id);
      return [update ? update : point];
    });
    this.points = [...updates.values(), ...retained];
    this.refreshChangedPoints(!this.busy);
  }

  async confirmDeleteTarget(target: DeleteTarget, pointRetention: PointRetention) {
    if (this.pending !== null) return;
    let destination: string | null = null;
    if (target.kind === "book") {
      await this.run("正在删除书籍…", async () => {
        await invoke("delete_book", { bookId: target.id, pointRetention });
        if (this.preview?.book_id === target.id) this.preview = null;
        if (page.params.bookId === target.id) destination = "/";
        await Promise.all([this.refreshBooks(), this.refreshPoints()]);
      });
    } else if (target.kind === "youtube") {
      await this.run("正在删除 YouTube 视频…", async () => {
        await invoke("delete_youtube_video", { videoId: target.id, pointRetention });
        if (this.video?.video_id === target.id) this.video = null;
        if (page.params.videoId === target.id) destination = "/";
        await Promise.all([this.refreshVideos(), this.refreshPoints()]);
      });
    } else if (target.kind === "podcast") {
      await this.run("正在删除播客节目…", async () => {
        await invoke("delete_podcast", { podcastId: target.id, pointRetention });
        if (this.podcast?.show.podcast_id === target.id) {
          if (page.params.episodeId === this.podcast.episode_id) destination = "/";
          this.podcast = null;
        }
        await Promise.all([this.refreshPodcasts(), this.refreshPoints()]);
      });
    } else {
      await this.run("正在删除单集…", async () => {
        const current = this.podcast;
        await invoke("delete_episode", { episodeId: target.id, pointRetention });
        if (current?.episode_id === target.id) {
          const next = current.episodes.find((episode) => episode.episode_id !== target.id);
          this.podcast = null;
          if (page.params.episodeId === target.id) destination = next ? `/podcasts/${encodeURIComponent(next.episode_id)}` : "/";
        } else if (current) {
          this.podcast = { ...current, episodes: current.episodes.filter((episode) => episode.episode_id !== target.id) };
        }
        await Promise.all([this.refreshPodcasts(), this.refreshPoints()]);
      });
    }
    if (destination) await goto(destination, { replaceState: true });
  }

  readerAnnotations = $derived.by<ReaderAnnotations>(() => {
    const chapter = this.preview?.chapters[this.selectedChapter];
    const source: ContentChatSource | undefined = this.preview && chapter
      ? { kind: "chapter", book_id: this.preview.book_id, number: chapter.number }
      : this.podcast ? { kind: "podcast", episode_id: this.podcast.episode_id }
      : this.video ? { kind: "video", video_id: this.video.video_id } : undefined;
    const points = this.points.filter((point) => !point.source_deleted && (
      source?.kind === "chapter" ? point.source_kind === "book" && point.source_id === source.book_id && point.chapter_number === source.number
        : source?.kind === "podcast" ? point.source_kind === "podcast" && point.source_id === source.episode_id
          : source?.kind === "video" && point.source_kind === "video" && point.source_id === source.video_id
    )).sort((a, b) => a.position - b.position);

    return {
      summary: chapter?.summary ?? this.podcast?.summary ?? this.video?.summary ?? null,
      points,
      busy: this.busy,
      onReview: () => { if (source) openReview({ source }); },
      onGenerateSummary: () => source ? this.generateSummary(source) : Promise.resolve(false),
      onExtractPoints: () => source ? this.run("正在 AI 提取知识卡片…", async () => {
        await invoke("extract_points", { source });
        await this.refreshPoints();
      }) : Promise.resolve(false),
      onAddPoint: (content) => source ? this.run("正在保存知识卡片…", async () => {
        await invoke("add_point", { source, content });
        await this.refreshPoints();
      }) : Promise.resolve(false),
      onSetPointsStatus: (pointIds, status) => this.run("正在更新知识卡片…", async () => {
        try {
          for (const pointId of pointIds) {
            const updated = await invoke<PointItem>("update_point_status", { pointId, status });
            this.handlePointUpdated(updated);
          }
        } finally {
          await this.refreshPoints();
        }
      }),
      onDeletePoints: (pointIds) => this.run("正在删除知识卡片…", async () => {
        try {
          for (const pointId of pointIds) {
            await invoke("delete_point", { pointId });
            this.handlePointsChanged({ deleted_ids: [pointId], updated: [] });
          }
        } finally {
          await this.refreshPoints();
        }
      }),
    };
  });

  private async generateSummary(source: ContentChatSource) {
    return this.run("正在生成摘要…", async () => {
      const summary = await invoke<string>("generate_summary", { source });
      if (source.kind === "chapter" && this.preview?.book_id === source.book_id) {
        this.preview = {
          ...this.preview,
          chapters: this.preview.chapters.map((chapter) =>
            chapter.number === source.number ? { ...chapter, summary } : chapter),
        };
      } else if (source.kind === "podcast" && this.podcast?.episode_id === source.episode_id) {
        this.podcast = { ...this.podcast, summary };
      } else if (source.kind === "video" && this.video?.video_id === source.video_id) {
        this.video = { ...this.video, summary };
      }
    });
  }

  private async run(message: string, action: () => Promise<void>) {
    if (this.pending !== null) return false;
    this.pending = message;
    this.notice = "";
    try {
      await action();
      return true;
    } catch (error) {
      this.notice = error instanceof Error ? error.message : String(error);
      return false;
    } finally {
      this.pending = null;
    }
  }
}
