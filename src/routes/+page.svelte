<script lang="ts">
  import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import AddLinkDialog from "#lib/components/add-link-dialog.svelte";
  import BookReader from "#lib/components/book-reader.svelte";
  import DeleteConfirmDialog, {
    type DeleteTarget,
  } from "#lib/components/delete-confirm-dialog.svelte";
  import LibraryHome from "#lib/components/library-home.svelte";
  import MobileReaderBar from "#lib/components/mobile-reader-bar.svelte";
  import PodcastEpisode from "#lib/components/podcast-episode.svelte";
  import PointReview from "#lib/components/point-review.svelte";
  import ReaderSidebar from "#lib/components/reader-sidebar.svelte";
  import SettingsDialog from "#lib/components/settings-dialog.svelte";
  import StatusToast from "#lib/components/status-toast.svelte";
  import YoutubeVideoDetail from "#lib/components/youtube-video.svelte";
  import type {
    Book,
    BookPreview,
    ChapterAnalysis,
    GeminiModelInfo,
    PodcastExtractProgress,
    PodcastItem,
    PodcastMetadata,
    PointChanges,
    PointItem,
    PointRetention,
    SettingsView,
    YoutubeVideo,
  } from "#lib/types.js";

  let books = $state.raw<Book[]>([]);
  let podcasts = $state.raw<PodcastMetadata[]>([]);
  let videos = $state.raw<YoutubeVideo[]>([]);
  let points = $state.raw<PointItem[]>([]);
  let settings = $state.raw<SettingsView | null>(null);
  let geminiModels = $state.raw<GeminiModelInfo[]>([]);
  let preview = $state.raw<BookPreview | null>(null);
  let podcast = $state.raw<PodcastItem | null>(null);
  let video = $state.raw<YoutubeVideo | null>(null);
  let reviewMode = $state(false);
  let pointMergeOpen = $state(false);
  let selectedChapter = $state<number | null>(null);
  let pending = $state<string | null>(null);
  let notice = $state("");
  let linkDialogOpen = $state(false);
  let linkSource = $state<"podcast" | "youtube">("podcast");
  let settingsDialogOpen = $state(false);
  let deleteTarget = $state<DeleteTarget | null>(null);
  let epubPicker: HTMLInputElement;

  const inDetailView = $derived(Boolean(reviewMode || preview || podcast || video));
  const inboxPointCount = $derived(
    points.reduce((count, item) => count + (item.status === "inbox" && !item.merged_into ? 1 : 0), 0),
  );

  onMount(() => {
    if (isTauri()) {
      void run("正在打开资料库…", async () => {
        await Promise.all([refreshBooks(), refreshPodcasts(), refreshVideos(), refreshPoints(), refreshSettings()]);
      });
      void refreshGeminiModels();
    }
  });

  async function refreshBooks() {
    books = await invoke<Book[]>("list_books");
  }

  async function refreshPodcasts() {
    podcasts = await invoke<PodcastMetadata[]>("list_podcasts");
  }

  async function refreshVideos() {
    videos = await invoke<YoutubeVideo[]>("list_youtube_videos");
  }

  function openLinkDialog(source: "podcast" | "youtube") {
    linkSource = source;
    linkDialogOpen = true;
  }

  async function loadYoutube(source: { url: string } | { videoId: string }) {
    if (!isTauri()) {
      notice = "请在 Sapere 桌面应用中添加 YouTube 视频。";
      return;
    }
    const importing = "url" in source;
    await run(importing ? "正在读取 YouTube 视频…" : "正在打开视频…", async () => {
      const loaded = await invoke<YoutubeVideo>(
        importing ? "import_youtube_video" : "open_youtube_video",
        source,
      );
      goHome();
      video = loaded;
      if (importing) await refreshVideos();
    });
  }

  async function loadYoutubePlayer(videoId: string) {
    let url: string | null = null;
    await run("正在加载 YouTube 播放器…", async () => {
      url = await invoke<string>("youtube_player_url", { videoId });
    });
    return url;
  }

  async function extractYoutubeTranscript(videoId: string) {
    await run("正在读取 YouTube 文字稿…", async () => {
      const updated = await invoke<YoutubeVideo>("extract_youtube_transcript", { videoId });
      if (video?.video_id === videoId) video = updated;
    });
  }

  async function refreshPoints() {
    points = await invoke<PointItem[]>("list_points");
  }

  async function refreshSettings() {
    settings = await invoke<SettingsView>("get_settings");
  }

  async function refreshGeminiModels() {
    if (!isTauri()) return;
    try {
      geminiModels = await invoke<GeminiModelInfo[]>("list_gemini_models");
    } catch {
      geminiModels = [];
    }
  }

  async function saveApiKey(apiKey: string) {
    if (!isTauri()) {
      notice = "请在 Sapere 桌面应用中修改设置。";
      return;
    }
    await run("正在保存设置…", async () => {
      settings = await invoke<SettingsView>("save_gemini_api_key", { apiKey });
    });
    void refreshGeminiModels();
  }

  async function clearApiKey() {
    if (!isTauri()) {
      notice = "请在 Sapere 桌面应用中修改设置。";
      return;
    }
    await run("正在清除已保存的 API Key…", async () => {
      settings = await invoke<SettingsView>("save_gemini_api_key", { apiKey: "" });
    });
    void refreshGeminiModels();
  }

  async function loadPodcast(source: { url: string } | { podcastId: string } | { episodeId: string }) {
    if (!isTauri()) {
      notice = "请在 Sapere 桌面应用中添加播客。";
      return;
    }
    const importing = "url" in source;
    await run(importing ? "正在读取小宇宙单集…" : "正在打开播客…", async () => {
      const command = importing
        ? "import_podcast"
        : "podcastId" in source
          ? "open_podcast"
          : "open_episode";
      showPodcast(await invoke<PodcastItem>(command, source));
      if (importing) await refreshPodcasts();
    });
  }

  async function extractPodcast(episode: PodcastItem) {
    await run("正在准备提取要点…", async () => {
      const progress = new Channel<PodcastExtractProgress>((update) => {
        if (update.stage === "downloading") {
          const downloaded = (update.bytes / 1_000_000).toFixed(1);
          const size = update.total
            ? `${downloaded} / ${(update.total / 1_000_000).toFixed(1)} MB`
            : `${downloaded} MB`;
          pending = `正在下载播客音频… ${size}`;
        } else if (update.stage === "splitting") {
          pending = `正在切分音频（已切分 ${update.chunks} 段）…`;
        } else if (update.stage === "transcribing") {
          pending = `正在转录播客（已完成 ${update.completed}/${update.total} 段）…`;
        } else {
          pending = "正在提取要点与摘要…";
        }
      });
      try {
        const updated = await invoke<PodcastItem>("extract_podcast", {
          episodeId: episode.episode_id,
          progress,
        });
        showPodcast(updated);
        await refreshPoints();
      } catch (error) {
        const refreshed = await invoke<PodcastItem>("open_episode", {
          episodeId: episode.episode_id,
        }).catch(() => null);
        if (refreshed) showPodcast(refreshed);
        throw error;
      }
    });
  }

  function goHome() {
    reviewMode = false;
    preview = null;
    podcast = null;
    video = null;
    selectedChapter = null;
  }

  function showPodcast(episode: PodcastItem) {
    reviewMode = false;
    podcast = episode;
    video = null;
    preview = null;
    selectedChapter = null;
  }

  function openReview() {
    reviewMode = true;
    if (isTauri() && pending === null) {
      void refreshPoints().catch((error) => {
        notice = error instanceof Error ? error.message : String(error);
      });
    }
  }

  function selectChapter(index: number | null) {
    reviewMode = false;
    selectedChapter = index;
  }

  function syncReaderPoints(source: PointItem) {
    if (source.source_deleted) return;
    const sourcePoints = () =>
      points
        .filter(
          (point) =>
            !point.source_deleted &&
            point.source_kind === source.source_kind &&
            point.source_id === source.source_id &&
            point.chapter_number === source.chapter_number,
        )
        .sort((a, b) => a.position - b.position)
        .map((point) => point.content);

    if (source.source_kind === "book" && preview?.book_id === source.source_id) {
      preview = {
        ...preview,
        chapters: preview.chapters.map((chapter) =>
          chapter.number === source.chapter_number && chapter.analysis
            ? { ...chapter, analysis: { ...chapter.analysis, points: sourcePoints() } }
            : chapter,
        ),
      };
    } else if (
      source.source_kind === "podcast" &&
      podcast?.episode_id === source.source_id &&
      podcast.analysis
    ) {
      podcast = { ...podcast, analysis: { ...podcast.analysis, points: sourcePoints() } };
    }
  }

  function handlePointUpdated(updated: PointItem) {
    const previous = points.find((point) => point.point_id === updated.point_id);
    points = points.map((point) => (point.point_id === updated.point_id ? updated : point));
    if (previous?.content !== updated.content) syncReaderPoints(updated);
  }

  function handlePointsChanged({ deleted_ids, updated }: PointChanges) {
    const deletedIds = new Set(deleted_ids);
    const updates = new Map(updated.map((point) => [point.point_id, point]));
    const deleted = points.filter((point) => deletedIds.has(point.point_id));
    const retained = points.flatMap((point) => {
      if (deletedIds.has(point.point_id)) return [];
      const update = updates.get(point.point_id);
      updates.delete(point.point_id);
      return [update ?? point];
    });
    points = [...updates.values(), ...retained];
    for (const point of deleted) syncReaderPoints(point);
  }

  function triggerImportEpub() {
    if (pending === null) epubPicker.click();
  }

  async function chooseEpub(event: Event) {
    const picker = event.currentTarget as HTMLInputElement;
    const file = picker.files?.[0];
    picker.value = "";
    if (!file || pending !== null) return;
    if (!/\.epub$/i.test(file.name) || file.size === 0 || file.size > 64 * 1024 * 1024) {
      notice = "请选择不超过 64 MB 的 EPUB 文件。";
      return;
    }
    if (!isTauri()) {
      notice = "请在 Sapere 桌面应用中打开 EPUB。";
      return;
    }
    await run("正在导入 EPUB…", async () => {
      showBook(
        await invoke<BookPreview>("import_epub", await file.arrayBuffer(), {
          headers: { "x-epub-filename": encodeURIComponent(file.name) },
        }),
      );
      await refreshBooks();
    });
  }

  function showBook(book: BookPreview) {
    reviewMode = false;
    podcast = null;
    video = null;
    preview = book;
    selectedChapter =
      book.summary || book.chapters.some((item) => item.analysis?.points.length) ? null : 0;
  }

  function hasChapterSummaries(book: BookPreview) {
    return book.chapters.some((item) => item.analysis?.summary);
  }

  async function openBook(bookId: string) {
    await run("", async () => {
      showBook(await invoke<BookPreview>("open_book", { bookId }));
    });
  }

  async function confirmDeleteTarget(target: DeleteTarget, pointRetention: PointRetention) {
    if (pending !== null) return;
    deleteTarget = null;
    if (target.kind === "book") {
      await run("正在删除书籍…", async () => {
        await invoke("delete_book", { bookId: target.id, pointRetention });
        if (preview?.book_id === target.id) preview = null;
        await Promise.all([refreshBooks(), refreshPoints()]);
      });
    } else if (target.kind === "youtube") {
      await run("正在删除 YouTube 视频…", async () => {
        await invoke("delete_youtube_video", { videoId: target.id });
        if (video?.video_id === target.id) goHome();
        await refreshVideos();
      });
    } else if (target.kind === "podcast") {
      await run("正在删除播客节目…", async () => {
        await invoke("delete_podcast", { podcastId: target.id, pointRetention });
        if (podcast?.show.podcast_id === target.id) goHome();
        await Promise.all([refreshPodcasts(), refreshPoints()]);
      });
    } else {
      await run("正在删除单集…", async () => {
        const current = podcast;
        await invoke("delete_episode", { episodeId: target.id, pointRetention });
        if (current?.episode_id === target.id) {
          const next = current.episodes.find((episode) => episode.episode_id !== target.id);
          goHome();
          if (next) {
            showPodcast(await invoke<PodcastItem>("open_episode", { episodeId: next.episode_id }));
          }
        } else if (current) {
          podcast = {
            ...current,
            episodes: current.episodes.filter((episode) => episode.episode_id !== target.id),
          };
        }
        await Promise.all([refreshPodcasts(), refreshPoints()]);
      });
    }
  }

  function handleWindowContextMenu(event: MouseEvent) {
    if (event.defaultPrevented) return;
    const target = event.target;
    if (
      target instanceof HTMLInputElement ||
      target instanceof HTMLTextAreaElement ||
      (target instanceof HTMLElement && target.isContentEditable)
    ) {
      return;
    }
    if (window.getSelection()?.toString().trim()) return;
    event.preventDefault();
  }

  async function analyzeChapters(book: BookPreview) {
    const chapters = book.chapters.filter((item) => !item.analysis);
    await run(chapters.length ? "正在提炼章节…" : "正在生成简介…", async () => {
      selectedChapter = null;
      const failures: string[] = [];
      let currentBook = book;
      let completed = book.chapters.length - chapters.length;
      const progress = () => `正在提炼章节（已完成 ${completed}/${book.chapters.length}）…`;
      if (chapters.length) pending = progress();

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
            preview = currentBook;
            completed += 1;
            pending = progress();
          } catch (error) {
            const detail = error instanceof Error ? error.message : String(error);
            failures.push(`「${item.title}」提炼失败。${detail}`);
            notice = failures.join("\n");
          }
        }),
      );

      await refreshPoints().catch(() => {});

      if (failures.length || currentBook.summary || !hasChapterSummaries(currentBook)) return;
      pending = "正在生成简介…";
      try {
        const summary = await invoke<string>("summarize_book", { bookId: book.book_id });
        preview = { ...currentBook, summary };
      } catch (error) {
        const detail = error instanceof Error ? error.message : String(error);
        notice = `简介生成失败。${detail}`;
      }
    });
  }

  async function run(message: string, action: () => Promise<void>) {
    if (pending !== null) return;
    pending = message;
    notice = "";
    try {
      await action();
    } catch (error) {
      notice = error instanceof Error ? error.message : String(error);
    } finally {
      pending = null;
    }
  }
</script>

<svelte:head>
  <title>Sapere</title>
</svelte:head>

<svelte:window oncontextmenu={handleWindowContextMenu} />

<main class="flex h-dvh min-w-0 flex-col overflow-hidden bg-background">
  <input
    bind:this={epubPicker}
    type="file"
    accept=".epub,application/epub+zip"
    hidden
    disabled={!!pending}
    onchange={chooseEpub}
  />

  {#if !inDetailView}
    <LibraryHome
      {books}
      {podcasts}
      {videos}
      {inboxPointCount}
      {settings}
      busy={!!pending}
      onImportEpub={triggerImportEpub}
      onAddPodcast={() => openLinkDialog("podcast")}
      onAddYoutube={() => openLinkDialog("youtube")}
      onOpenSettings={() => (settingsDialogOpen = true)}
      onSelectReview={openReview}
      onSelectBook={(bookId) => void openBook(bookId)}
      onSelectPodcast={(podcastId) => void loadPodcast({ podcastId })}
      onSelectYoutube={(videoId) => void loadYoutube({ videoId })}
      onDeleteBook={(book) => (deleteTarget = { kind: "book", id: book.book_id, title: book.title })}
      onDeletePodcast={(show) =>
        (deleteTarget = { kind: "podcast", id: show.podcast_id, title: show.title })}
      onDeleteYoutube={(item) =>
        (deleteTarget = { kind: "youtube", id: item.video_id, title: item.title })}
    />
  {:else}
    <div class="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)] md:grid-cols-[15rem_minmax(0,1fr)] xl:grid-cols-[16rem_minmax(0,1fr)]">
      <ReaderSidebar
        book={preview}
        {podcast}
        {selectedChapter}
        reviewActive={reviewMode}
        {inboxPointCount}
        {settings}
        busy={!!pending}
        inert={pointMergeOpen}
        onGoHome={goHome}
        onSelectReview={openReview}
        onSelectChapter={selectChapter}
        onSelectEpisode={(episodeId) => void loadPodcast({ episodeId })}
        onDeleteEpisode={(episode) =>
          (deleteTarget = { kind: "episode", id: episode.episode_id, title: episode.title })}
        onOpenSettings={() => (settingsDialogOpen = true)}
      />

      <div class="flex min-h-0 min-w-0 flex-col overflow-hidden">
        <MobileReaderBar
          book={preview}
          {podcast}
          {selectedChapter}
          {reviewMode}
          {inboxPointCount}
          busy={!!pending}
          inert={pointMergeOpen}
          onGoHome={goHome}
          onSelectChapter={selectChapter}
          onSelectEpisode={(episodeId) => void loadPodcast({ episodeId })}
          onSelectReview={openReview}
          onOpenSettings={() => (settingsDialogOpen = true)}
        />

        {#if reviewMode}
          <PointReview
            {points}
            models={geminiModels}
            busy={!!pending}
            onPointUpdated={handlePointUpdated}
            onPointsChanged={handlePointsChanged}
            onError={(message) => (notice = message)}
            onMergeOpenChange={(open) => (pointMergeOpen = open)}
          />
        {:else if preview}
          {#key preview.book_id}
            <BookReader
              book={preview}
              bind:selected={selectedChapter}
              busy={!!pending}
              onAnalyze={(book) => void analyzeChapters(book)}
            />
          {/key}
        {:else if video}
          {#key video.video_id}
            <YoutubeVideoDetail
              {video}
              busy={!!pending}
              onPlay={loadYoutubePlayer}
              onExtractTranscript={extractYoutubeTranscript}
            />
          {/key}
        {:else if podcast}
          {#key podcast.episode_id}
            <PodcastEpisode
              episode={podcast}
              loading={!!pending}
              onExtract={() => podcast && void extractPodcast(podcast)}
            />
          {/key}
        {/if}
      </div>
    </div>
  {/if}
</main>

<AddLinkDialog
  bind:open={linkDialogOpen}
  source={linkSource}
  busy={!!pending}
  onSubmit={(url) => (linkSource === "youtube" ? loadYoutube({ url }) : loadPodcast({ url }))}
/>

<SettingsDialog
  bind:open={settingsDialogOpen}
  {settings}
  busy={!!pending}
  onSave={saveApiKey}
  onClear={clearApiKey}
/>

<DeleteConfirmDialog
  bind:target={deleteTarget}
  busy={!!pending}
  onConfirm={(target, pointRetention) => void confirmDeleteTarget(target, pointRetention)}
/>

<StatusToast {pending} {notice} onDismissNotice={() => (notice = "")} />
