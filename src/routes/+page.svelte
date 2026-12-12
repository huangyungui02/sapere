<script lang="ts">
  import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { ArrowLeft, Layers, Settings } from "@lucide/svelte";
  import AddPodcastDialog from "#lib/components/add-podcast-dialog.svelte";
  import BookReader from "#lib/components/book-reader.svelte";
  import LibraryHome from "#lib/components/library-home.svelte";
  import PodcastEpisode from "#lib/components/podcast-episode.svelte";
  import PointReview from "#lib/components/point-review.svelte";
  import ReaderSidebar from "#lib/components/reader-sidebar.svelte";
  import SettingsDialog from "#lib/components/settings-dialog.svelte";
  import StatusToast from "#lib/components/status-toast.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import type {
    Book,
    BookPreview,
    ChapterAnalysis,
    PodcastExtractProgress,
    PodcastItem,
    PointItem,
    SettingsView,
  } from "#lib/types.js";

  let books = $state.raw<Book[]>([]);
  let podcasts = $state.raw<PodcastItem[]>([]);
  let points = $state.raw<PointItem[]>([]);
  let settings = $state.raw<SettingsView | null>(null);
  let preview = $state.raw<BookPreview | null>(null);
  let podcast = $state.raw<PodcastItem | null>(null);
  let reviewMode = $state(false);
  let selectedChapter = $state<number | null>(null);
  let pending = $state<string | null>(null);
  let notice = $state("");
  let podcastDialogOpen = $state(false);
  let settingsDialogOpen = $state(false);
  let deleteTarget = $state<{ kind: "book" | "podcast"; id: string; title: string } | null>(null);
  let epubPicker: HTMLInputElement;

  const inDetailView = $derived(Boolean(reviewMode || preview || podcast));

  const inboxPointCount = $derived(
    points.reduce((count, item) => count + (item.status === "inbox" ? 1 : 0), 0),
  );

  onMount(() => {
    if (isTauri()) {
      void run("正在打开资料库…", async () => {
        await Promise.all([refreshBooks(), refreshPodcasts(), refreshPoints(), refreshSettings()]);
      });
    }
  });

  async function refreshBooks() {
    books = await invoke<Book[]>("list_books");
  }

  async function refreshPodcasts() {
    podcasts = await invoke<PodcastItem[]>("list_podcasts");
  }

  async function refreshPoints() {
    points = await invoke<PointItem[]>("list_points");
  }

  async function refreshSettings() {
    settings = await invoke<SettingsView>("get_settings");
  }

  async function saveApiKey(apiKey: string) {
    if (!isTauri()) {
      notice = "请在 Sapere 桌面应用中修改设置。";
      return;
    }
    await run("正在保存设置…", async () => {
      settings = await invoke<SettingsView>("save_gemini_api_key", { apiKey });
    });
  }

  async function clearApiKey() {
    if (!isTauri()) {
      notice = "请在 Sapere 桌面应用中修改设置。";
      return;
    }
    await run("正在清除已保存的 API Key…", async () => {
      settings = await invoke<SettingsView>("save_gemini_api_key", { apiKey: "" });
    });
  }

  async function loadPodcast(source: { url: string } | { episodeId: string }) {
    if (!isTauri()) {
      notice = "请在 Sapere 桌面应用中添加播客。";
      return;
    }
    const importing = "url" in source;
    await run(importing ? "正在读取小宇宙单集…" : "正在打开播客…", async () => {
      const command = importing ? "import_podcast" : "open_podcast";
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
        await Promise.all([refreshPodcasts(), refreshPoints()]);
      } catch (error) {
        const refreshed = await invoke<PodcastItem>("open_podcast", {
          episodeId: episode.episode_id,
        }).catch(() => null);
        if (refreshed) {
          showPodcast(refreshed);
          await refreshPodcasts().catch(() => {});
        }
        throw error;
      }
    });
  }

  function goHome() {
    reviewMode = false;
    preview = null;
    podcast = null;
    selectedChapter = null;
  }

  function showPodcast(episode: PodcastItem) {
    reviewMode = false;
    podcast = episode;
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

  function handlePointUpdated(updated: PointItem) {
    points = points.map((item) => (item.point_id === updated.point_id ? updated : item));
  }

  function handlePointDeleted(pointId: string) {
    points = points.filter((item) => item.point_id !== pointId);
  }

  function triggerImportEpub() {
    if (pending === null) {
      epubPicker.click();
    }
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
    preview = book;
    selectedChapter =
      book.summary || book.chapters.some((item) => item.analysis?.points.length) ? null : 0;
  }

  function hasChapterSummaries(book: BookPreview) {
    return book.chapters.some((item) => item.analysis?.is_substantive && item.analysis.summary.trim());
  }

  async function openBook(bookId: string) {
    await run("", async () => {
      showBook(await invoke<BookPreview>("open_book", { bookId }));
    });
  }

  async function deleteBook(bookId: string) {
    await run("正在删除书籍…", async () => {
      await invoke("delete_book", { bookId });
      if (preview?.book_id === bookId) preview = null;
      await Promise.all([refreshBooks(), refreshPoints()]);
    });
  }

  async function deletePodcast(episodeId: string) {
    await run("正在删除播客…", async () => {
      await invoke("delete_podcast", { episodeId });
      if (podcast?.episode_id === episodeId) podcast = null;
      await Promise.all([refreshPodcasts(), refreshPoints()]);
    });
  }

  async function confirmDeleteTarget() {
    const target = deleteTarget;
    if (!target || pending !== null) return;
    deleteTarget = null;
    if (target.kind === "book") {
      await deleteBook(target.id);
    } else {
      await deletePodcast(target.id);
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
      {inboxPointCount}
      {settings}
      busy={!!pending}
      onImportEpub={triggerImportEpub}
      onAddPodcast={() => (podcastDialogOpen = true)}
      onOpenSettings={() => (settingsDialogOpen = true)}
      onSelectReview={openReview}
      onSelectBook={(bookId) => void openBook(bookId)}
      onSelectPodcast={(episodeId) => void loadPodcast({ episodeId })}
      onDeleteBook={(book) => (deleteTarget = { kind: "book", id: book.book_id, title: book.title })}
      onDeletePodcast={(episode) =>
        (deleteTarget = { kind: "podcast", id: episode.episode_id, title: episode.title })}
    />
  {:else}
    <div class="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)] md:grid-cols-[15rem_minmax(0,1fr)] xl:grid-cols-[16rem_minmax(0,1fr)]">
      <ReaderSidebar
        book={preview}
        {selectedChapter}
        reviewActive={reviewMode}
        {inboxPointCount}
        {settings}
        busy={!!pending}
        onGoHome={goHome}
        onSelectReview={openReview}
        onSelectChapter={selectChapter}
        onOpenSettings={() => (settingsDialogOpen = true)}
      />

      <div class="flex min-h-0 min-w-0 flex-col overflow-hidden">
        <div class="flex shrink-0 items-center justify-between gap-2 border-b bg-muted/35 px-3 py-2 md:hidden">
          <div class="flex min-w-0 flex-1 items-center gap-1.5">
            <Button variant="ghost" size="sm" disabled={!!pending} onclick={goHome}>
              <ArrowLeft data-icon="inline-start" aria-hidden="true" />
              资料库
            </Button>
            {#if preview}
              <select
                aria-label="选择章节"
                class="h-8 min-w-0 flex-1 truncate rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-2 focus-visible:outline-ring"
                value={reviewMode ? "__review__" : (selectedChapter ?? "")}
                onchange={(event) => {
                  const value = event.currentTarget.value;
                  if (value === "__review__") return;
                  selectChapter(value === "" ? null : Number(value));
                }}
              >
                {#if reviewMode}
                  <option value="__review__" disabled>选择章节</option>
                {/if}
                <option value="">全书概览</option>
                {#each preview.chapters as item, index (item.number)}
                  <option value={index}>{item.title}</option>
                {/each}
              </select>
            {/if}
          </div>

          <div class="flex shrink-0 items-center gap-1">
            <Button
              variant={reviewMode ? "secondary" : "ghost"}
              size="sm"
              disabled={!!pending}
              onclick={openReview}
            >
              <Layers data-icon="inline-start" aria-hidden="true" />
              <span>回顾</span>
              {#if inboxPointCount > 0}
                <span class="rounded-full bg-primary/10 px-1.5 py-0.5 text-[0.6875rem] font-medium leading-none tabular-nums text-primary">
                  {inboxPointCount}
                </span>
              {/if}
            </Button>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="设置"
              title="设置"
              onclick={() => (settingsDialogOpen = true)}
            >
              <Settings aria-hidden="true" />
            </Button>
          </div>
        </div>

        {#if reviewMode}
          <PointReview
            {points}
            busy={!!pending}
            onPointUpdated={handlePointUpdated}
            onPointDeleted={handlePointDeleted}
            onError={(message) => (notice = message)}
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

<AddPodcastDialog
  bind:open={podcastDialogOpen}
  busy={!!pending}
  onSubmit={(url) => loadPodcast({ url })}
/>

<SettingsDialog
  bind:open={settingsDialogOpen}
  {settings}
  busy={!!pending}
  onSave={saveApiKey}
  onClear={clearApiKey}
/>

<Dialog.Root
  open={deleteTarget !== null}
  onOpenChange={(open) => {
    if (!open) deleteTarget = null;
  }}
>
  <Dialog.Content class="sm:max-w-sm">
    <Dialog.Header>
      <Dialog.Title>{deleteTarget?.kind === "book" ? "删除书籍" : "删除播客"}</Dialog.Title>
      <Dialog.Description>
        {#if deleteTarget?.kind === "book"}
          确定删除「{deleteTarget.title}」及其所有章节和图片？此操作不可撤销。
        {:else if deleteTarget}
          确定删除「{deleteTarget.title}」及其转录文本？此操作不可撤销。
        {/if}
      </Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button type="button" variant="outline" disabled={!!pending} onclick={() => (deleteTarget = null)}>
        取消
      </Button>
      <Button type="button" variant="destructive" disabled={!!pending} onclick={() => void confirmDeleteTarget()}>
        确认删除
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<StatusToast {pending} {notice} onDismissNotice={() => (notice = "")} />
