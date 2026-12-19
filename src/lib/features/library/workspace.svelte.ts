import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import type { DeleteTarget } from "#lib/components/delete-confirm-dialog.svelte";
import type {
  Book,
  BookPreview,
  ChapterAnalysis,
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

function hasChapterSummaries(book: BookPreview) {
  return book.chapters.some((item) => item.analysis?.summary);
}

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
  reviewMode = $state(false);
  selectedChapter = $state<number | null>(null);
  pending = $state<string | null>(null);
  notice = $state("");
  private youtubeAvatarLookups = new Set<string>();

  channelVideos = $derived.by(() => {
    const current = this.video;
    if (!current) return [];
    const videos = this.videos.filter((video) => video.channel_id === current.channel_id);
    return videos.some((video) => video.video_id === current.video_id) ? videos : [...videos, current];
  });

  inDetailView = $derived(Boolean(this.reviewMode || this.preview || this.podcast || this.video));
  inboxPointCount = $derived(
    this.points.reduce(
      (count, item) => count + (item.status === "inbox" && !item.merged_into ? 1 : 0),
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

  private refreshChangedPoints() {
    if (this.pointRefreshPending) {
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
    const importing = "url" in source;
    await this.run(importing ? "正在读取 YouTube 视频…" : "正在打开视频…", async () => {
      const loaded = await invoke<YoutubeVideo>(
        importing ? "import_youtube_video" : "open_youtube_video",
        source,
      );
      this.goHome();
      this.video = loaded;
      if (importing) await this.refreshVideos();
    });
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
    const importing = "url" in source;
    await this.run(importing ? "正在读取小宇宙单集…" : "正在打开播客…", async () => {
      const command = importing
        ? "import_podcast"
        : "podcastId" in source
          ? "open_podcast"
          : "open_episode";
      this.showPodcast(await invoke<PodcastItem>(command, source));
      if (importing) await this.refreshPodcasts();
    });
  }

  async extractPodcast(episode: PodcastItem, transcriptOnly = false) {
    await this.run(transcriptOnly ? "正在准备提取文字稿…" : "正在准备提取要点…", async () => {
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
        } else {
          this.pending = "正在提取要点与摘要…";
        }
      });
      try {
        const updated = await invoke<PodcastItem>("extract_podcast", {
          episodeId: episode.episode_id,
          progress,
          transcriptOnly,
        });
        this.showPodcast(updated);
        if (!transcriptOnly) await this.refreshPoints();
      } catch (error) {
        const refreshed = await invoke<PodcastItem>("open_episode", {
          episodeId: episode.episode_id,
        }).catch(() => null);
        if (refreshed) this.showPodcast(refreshed);
        throw error;
      }
    });
  }

  goHome() {
    this.reviewMode = false;
    this.preview = null;
    this.podcast = null;
    this.video = null;
    this.selectedChapter = null;
  }

  showPodcast(episode: PodcastItem) {
    this.reviewMode = false;
    this.podcast = episode;
    this.video = null;
    this.preview = null;
    this.selectedChapter = null;
  }

  openReview() {
    this.reviewMode = true;
    if (isTauri() && this.pending === null) {
      void this.refreshPoints().catch((error) => {
        this.notice = error instanceof Error ? error.message : String(error);
      });
    }
  }

  selectChapter(index: number | null) {
    this.reviewMode = false;
    this.selectedChapter = index;
  }

  showBook(book: BookPreview) {
    this.reviewMode = false;
    this.podcast = null;
    this.video = null;
    this.preview = book;
    this.selectedChapter =
      book.summary || book.chapters.some((item) => item.analysis?.points.length) ? null : 0;
  }

  async openBook(bookId: string) {
    await this.run("", async () => {
      this.showBook(await invoke<BookPreview>("open_book", { bookId }));
    });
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
    await this.run("正在导入 EPUB…", async () => {
      this.showBook(
        await invoke<BookPreview>("import_epub", await file.arrayBuffer(), {
          headers: { "x-epub-filename": encodeURIComponent(file.name) },
        }),
      );
      await this.refreshBooks();
    });
  }

  handlePointUpdated(updated: PointItem) {
    const previous = this.points.find((point) => point.point_id === updated.point_id);
    this.points = this.points.map((point) =>
      point.point_id === updated.point_id ? { ...updated, topic_id: point.topic_id ?? updated.topic_id } : point,
    );
    if (previous?.content !== updated.content) this.syncReaderPoints(updated);
    this.refreshChangedPoints();
  }

  handlePointsChanged({ deleted_ids, updated }: PointChanges) {
    const deletedIds = new Set(deleted_ids);
    const updates = new Map(updated.map((point) => [point.point_id, point]));
    const deleted = this.points.filter((point) => deletedIds.has(point.point_id));
    const retained = this.points.flatMap((point) => {
      if (deletedIds.has(point.point_id)) return [];
      const update = updates.get(point.point_id);
      updates.delete(point.point_id);
      return [update ? { ...update, topic_id: point.topic_id ?? update.topic_id } : point];
    });
    this.points = [...updates.values(), ...retained];
    for (const point of deleted) this.syncReaderPoints(point);
    this.refreshChangedPoints();
  }

  async confirmDeleteTarget(target: DeleteTarget, pointRetention: PointRetention) {
    if (this.pending !== null) return;
    if (target.kind === "book") {
      await this.run("正在删除书籍…", async () => {
        await invoke("delete_book", { bookId: target.id, pointRetention });
        if (this.preview?.book_id === target.id) this.preview = null;
        await Promise.all([this.refreshBooks(), this.refreshPoints()]);
      });
    } else if (target.kind === "youtube") {
      await this.run("正在删除 YouTube 视频…", async () => {
        await invoke("delete_youtube_video", { videoId: target.id });
        if (this.video?.video_id === target.id) this.goHome();
        await this.refreshVideos();
      });
    } else if (target.kind === "podcast") {
      await this.run("正在删除播客节目…", async () => {
        await invoke("delete_podcast", { podcastId: target.id, pointRetention });
        if (this.podcast?.show.podcast_id === target.id) this.goHome();
        await Promise.all([this.refreshPodcasts(), this.refreshPoints()]);
      });
    } else {
      await this.run("正在删除单集…", async () => {
        const current = this.podcast;
        await invoke("delete_episode", { episodeId: target.id, pointRetention });
        if (current?.episode_id === target.id) {
          const next = current.episodes.find((episode) => episode.episode_id !== target.id);
          this.goHome();
          if (next) {
            this.showPodcast(
              await invoke<PodcastItem>("open_episode", { episodeId: next.episode_id }),
            );
          }
        } else if (current) {
          this.podcast = {
            ...current,
            episodes: current.episodes.filter((episode) => episode.episode_id !== target.id),
          };
        }
        await Promise.all([this.refreshPodcasts(), this.refreshPoints()]);
      });
    }
  }

  async analyzeChapters(book: BookPreview) {
    const chapters = book.chapters.filter((item) => !item.analysis);
    await this.run(chapters.length ? "正在提炼章节…" : "正在生成简介…", async () => {
      this.selectedChapter = null;
      const failures: string[] = [];
      let currentBook = book;
      let completed = book.chapters.length - chapters.length;
      const progress = () => `正在提炼章节（已完成 ${completed}/${book.chapters.length}）…`;
      if (chapters.length) this.pending = progress();

      await Promise.all(
        chapters.map(async (item) => {
          try {
            const analysis = await invoke<ChapterAnalysis>("analyze_chapter", {
              bookId: book.book_id,
              number: item.number,
            });
            currentBook = {
              ...currentBook,
              chapters: currentBook.chapters.map((entry) =>
                entry.number === item.number ? { ...entry, analysis } : entry,
              ),
            };
            this.preview = currentBook;
            completed += 1;
            this.pending = progress();
          } catch (error) {
            const detail = error instanceof Error ? error.message : String(error);
            failures.push(`「${item.title}」提炼失败。${detail}`);
            this.notice = failures.join("\n");
          }
        }),
      );

      await this.refreshPoints().catch(() => {});

      if (failures.length || currentBook.summary || !hasChapterSummaries(currentBook)) return;
      this.pending = "正在生成简介…";
      try {
        const summary = await invoke<string>("summarize_book", { bookId: book.book_id });
        this.preview = { ...currentBook, summary };
      } catch (error) {
        const detail = error instanceof Error ? error.message : String(error);
        this.notice = `简介生成失败。${detail}`;
      }
    });
  }

  private syncReaderPoints(source: PointItem) {
    if (source.source_deleted) return;
    const sourcePoints = () =>
      this.points
        .filter(
          (point) =>
            !point.source_deleted &&
            point.source_kind === source.source_kind &&
            point.source_id === source.source_id &&
            point.chapter_number === source.chapter_number,
        )
        .sort((a, b) => a.position - b.position)
        .map((point) => point.content);

    if (source.source_kind === "book" && this.preview?.book_id === source.source_id) {
      this.preview = {
        ...this.preview,
        chapters: this.preview.chapters.map((chapter) =>
          chapter.number === source.chapter_number && chapter.analysis
            ? { ...chapter, analysis: { ...chapter.analysis, points: sourcePoints() } }
            : chapter,
        ),
      };
    } else if (
      source.source_kind === "podcast" &&
      this.podcast?.episode_id === source.source_id &&
      this.podcast.analysis
    ) {
      this.podcast = {
        ...this.podcast,
        analysis: { ...this.podcast.analysis, points: sourcePoints() },
      };
    }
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
