import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import { toast } from "svelte-sonner";
import type {
  Book,
  DeleteTarget,
  ClassificationResult,
  ChatModelInfo,
  PodcastMetadata,
  PointChanges,
  PointItem,
  PointRetention,
  SettingsView,
  ModelPreferences, ModelProvider, EmbeddingProgress,
  Topic,
  YoutubeVideo,
} from "#lib/types.js";

export type PendingOperation = {
  kind: "load-library" | "import-book" | "import-podcast" | "open-podcast" | "import-video"
    | "load-player" | "extract-transcript" | "generate-summary" | "extract-points"
    | "add-point" | "set-points-status" | "delete-points" | "save-key" | "clear-key" | "delete-source";
  message: string;
  pointIds?: string[];
};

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
  savingModels = $state(false);
  embeddingProgress = $state.raw<EmbeddingProgress | null>(null);
  chatModels = $state.raw<ChatModelInfo[]>([]);
  pending = $state.raw<PendingOperation | null>(null);
  private youtubeAvatarLookups = new Set<string>();

  pendingPointCount = $derived(
    this.points.reduce(
      (count, item) => count + (item.status === "pending" && !item.merged_into ? 1 : 0),
      0,
    ),
  );
  busy = $derived(this.pending !== null);

  init() {
    if (!isTauri()) return;
    void this.run({ kind: "load-library", message: "正在打开资料库" }, async () => {
      await Promise.all([
        this.refreshBooks(),
        this.refreshPodcasts(),
        this.refreshVideos(),
        this.refreshPoints(),
        this.refreshSettings(),
      ]);
    });
    void this.refreshChatModels();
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
    this.classificationProgress = "正在分析知识主题";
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
      this.reportError(error);
    } finally {
      this.classificationProgress = null;
    }
  }

  private refreshChangedPoints(refreshTopics = false) {
    if (refreshTopics || this.pointRefreshPending) {
      void this.refreshPoints().catch((error) => this.reportError(error));
    }
  }

  async refreshSettings() {
    this.settings = await invoke<SettingsView>("get_settings");
  }

  async refreshChatModels() {
    if (!isTauri()) return;
    try {
      this.chatModels = await invoke<ChatModelInfo[]>("list_chat_models");
    } catch {
      this.chatModels = [];
    }
  }

  async saveProvider(provider: ModelProvider, apiKey: string | null, baseUrl: string | null) {
    if (!isTauri()) return false;
    const saved = await this.run({ kind: apiKey === "" ? "clear-key" : "save-key", message: "正在保存服务商设置" }, async () => {
      this.settings = await invoke<SettingsView>("save_provider", { provider, apiKey, baseUrl });
    });
    if (saved) void this.refreshChatModels();
    return saved;
  }

  async verifyProvider(provider: ModelProvider) {
    try {
      await invoke("verify_provider", { provider });
      return true;
    } catch (error) {
      this.reportError(error);
      return false;
    }
  }

  async saveModels(models: ModelPreferences, confirmed: boolean) {
    if (this.savingModels || this.busy || !isTauri()) return false;
    this.savingModels = true;
    const progress = new Channel<EmbeddingProgress>();
    progress.onmessage = (value) => { this.embeddingProgress = value; };
    try {
      this.settings = await invoke<SettingsView>("save_model_preferences", { models, confirmed, progress });
      void this.refreshChatModels();
      void this.refreshPoints().catch((error) => this.reportError(error));
      toast.success("已保存模型配置");
      return true;
    } catch (error) {
      if (String(error).includes("已取消向量重建")) toast.info("已取消向量重建");
      else this.reportError(error);
      return false;
    } finally {
      this.savingModels = false;
      this.embeddingProgress = null;
    }
  }

  async cancelEmbeddingRebuild() {
    try {
      await invoke("cancel_embedding_rebuild");
    } catch (error) {
      this.reportError(error);
    }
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

  async deleteTarget(target: DeleteTarget, pointRetention: PointRetention) {
    let deleted = false;
    const commands = {
      book: { command: "delete_book", args: { bookId: target.id }, message: "正在删除书籍" },
      youtube: { command: "delete_youtube_video", args: { videoId: target.id }, message: "正在删除 YouTube 视频" },
      podcast: { command: "delete_podcast", args: { podcastId: target.id }, message: "正在删除播客节目" },
      episode: { command: "delete_episode", args: { episodeId: target.id }, message: "正在删除单集" },
    };
    const { command, args, message } = commands[target.kind];
    await this.run({ kind: "delete-source", message }, async () => {
      await invoke(command, { ...args, pointRetention });
      deleted = true;
      const refresh = target.kind === "book" ? this.refreshBooks()
        : target.kind === "youtube" ? this.refreshVideos() : this.refreshPodcasts();
      await Promise.all([refresh, this.refreshPoints()]);
    });
    return deleted;
  }

  reportError(error: unknown) {
    toast.error("操作失败", { description: error instanceof Error ? error.message : String(error) });
  }

  async run(operation: PendingOperation, action: (updateProgress: (message: string) => void) => Promise<void>, notifyProgress = false) {
    if (this.pending !== null) return false;
    this.pending = operation;
    const notification = notifyProgress ? toast.loading(operation.message) : undefined;
    let active = true;
    try {
      await action((message) => {
        if (!active) return;
        this.pending = { ...operation, message };
        if (notification !== undefined) toast.loading(message, { id: notification });
      });
      return true;
    } catch (error) {
      this.reportError(error);
      return false;
    } finally {
      active = false;
      this.pending = null;
      if (notification !== undefined) toast.dismiss(notification);
    }
  }
}
