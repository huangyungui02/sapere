<script lang="ts">
  import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { BookOpen, BookOpenText, Plus, Podcast, Settings } from "@lucide/svelte";
  import AddPodcastDialog from "#lib/components/add-podcast-dialog.svelte";
  import BookReader from "#lib/components/book-reader.svelte";
  import LibrarySidebar from "#lib/components/library-sidebar.svelte";
  import PodcastEpisode from "#lib/components/podcast-episode.svelte";
  import PointReview from "#lib/components/point-review.svelte";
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

  const librarySelection = $derived(
    reviewMode
      ? "review"
      : preview
        ? `book:${preview.book_id}`
        : podcast
          ? `podcast:${podcast.episode_id}`
          : "",
  );

  const inboxPointCount = $derived(
    points.reduce((count, item) => count + (item.status === "inbox" ? 1 : 0), 0),
  );

  onMount(() => {
    if (isTauri()) {
      void run("正在打开书库…", async () => {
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

  function showPodcast(episode: PodcastItem) {
    reviewMode = false;
    podcast = episode;
    preview = null;
  }

  function openReview() {
    reviewMode = true;
    preview = null;
    podcast = null;
    if (isTauri() && pending === null) {
      void refreshPoints().catch((error) => {
        notice = error instanceof Error ? error.message : String(error);
      });
    }
  }

  function handlePointUpdated(updated: PointItem) {
    points = points.map((item) => (item.point_id === updated.point_id ? updated : item));
  }

  function handlePointDeleted(pointId: string) {
    points = points.filter((item) => item.point_id !== pointId);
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

  function selectLibraryItem(event: Event) {
    const picker = event.currentTarget as HTMLSelectElement;
    const value = picker.value;
    picker.value = librarySelection;
    if (value === "review") {
      openReview();
      return;
    }
    const [kind, id] = value.split(":");
    if (kind === "book") void openBook(id);
    if (kind === "podcast") void loadPodcast({ episodeId: id });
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
  <header class="flex h-14 shrink-0 items-center justify-between gap-4 border-b px-4 sm:px-6">
    <div class="flex items-center gap-2.5">
      <span class="grid size-8 place-items-center rounded-lg bg-primary text-primary-foreground">
        <BookOpen size={17} aria-hidden="true" />
      </span>
      <h1 class="text-base font-semibold tracking-tight">Sapere</h1>
    </div>

    <input
      bind:this={epubPicker}
      type="file"
      accept=".epub,application/epub+zip"
      hidden
      disabled={!!pending}
      onchange={chooseEpub}
    />

    <div class="flex items-center gap-2">
      <Button size="sm" disabled={!!pending} onclick={() => pending === null && epubPicker.click()}>
        <Plus data-icon="inline-start" aria-hidden="true" />
        导入 EPUB
      </Button>
      <Button
        variant="outline"
        size="sm"
        disabled={!!pending}
        onclick={() => (podcastDialogOpen = true)}
      >
        <Podcast data-icon="inline-start" aria-hidden="true" />
        添加播客
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label="设置"
        title="设置"
        class="md:hidden"
        onclick={() => (settingsDialogOpen = true)}
      >
        <Settings aria-hidden="true" />
      </Button>
    </div>
  </header>

  <div class="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)] md:grid-cols-[13rem_minmax(0,1fr)] xl:grid-cols-[14rem_minmax(0,1fr)]">
    <LibrarySidebar
      {books}
      {podcasts}
      activeBookId={preview?.book_id ?? null}
      activePodcastId={podcast?.episode_id ?? null}
      reviewActive={reviewMode}
      {inboxPointCount}
      {settings}
      busy={!!pending}
      onSelectReview={openReview}
      onSelectBook={(bookId) => void openBook(bookId)}
      onSelectPodcast={(episodeId) => void loadPodcast({ episodeId })}
      onDeleteBook={(book) => (deleteTarget = { kind: "book", id: book.book_id, title: book.title })}
      onDeletePodcast={(episode) =>
        (deleteTarget = { kind: "podcast", id: episode.episode_id, title: episode.title })}
      onOpenSettings={() => (settingsDialogOpen = true)}
    />

    <div class="flex min-h-0 min-w-0 flex-col overflow-hidden">
      {#if books.length || podcasts.length || points.length || preview || reviewMode}
        <div class={["flex shrink-0 gap-2.5 border-b bg-muted/35 px-4 py-2 sm:px-6 lg:hidden", !preview && "md:hidden"]}>
          <label class="flex min-w-0 flex-1 items-center gap-2 md:hidden">
            <span class="shrink-0 text-xs font-medium text-muted-foreground">导航</span>
            <select
              class="h-8 min-w-0 flex-1 truncate rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-2 focus-visible:outline-ring disabled:opacity-50"
              value={librarySelection}
              disabled={!!pending}
              onchange={selectLibraryItem}
            >
              <option value="" disabled>选择页面</option>
              <option value="review">
                认知回顾{inboxPointCount > 0 ? `（${inboxPointCount}）` : ""}
              </option>
              {#if books.length}
                <optgroup label="书籍">
                  {#each books as book (book.book_id)}
                    <option value={`book:${book.book_id}`}>{book.title}</option>
                  {/each}
                </optgroup>
              {/if}
              {#if podcasts.length}
                <optgroup label="播客">
                  {#each podcasts as episode (episode.episode_id)}
                    <option value={`podcast:${episode.episode_id}`}>{episode.title}</option>
                  {/each}
                </optgroup>
              {/if}
            </select>
          </label>
          {#if reviewMode}
        <PointReview
          {points}
          busy={!!pending}
          onPointUpdated={handlePointUpdated}
          onPointDeleted={handlePointDeleted}
          onError={(message) => (notice = message)}
        />
      {:else if preview}
            <label class="flex min-w-0 flex-1 items-center gap-2">
              <span class="shrink-0 text-xs font-medium text-muted-foreground">章节</span>
              <select
                class="h-8 min-w-0 flex-1 truncate rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-2 focus-visible:outline-ring"
                value={selectedChapter ?? ""}
                onchange={(event) => {
                  const value = event.currentTarget.value;
                  selectedChapter = value === "" ? null : Number(value);
                }}
              >
                <option value="">全书概览</option>
                {#each preview.chapters as item, index (item.number)}
                  <option value={index}>{item.title}</option>
                {/each}
              </select>
            </label>
          {/if}
        </div>
      {/if}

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
      {:else}
        <div class="grid min-h-0 flex-1 place-items-center overflow-auto p-6 text-center">
          <div class="max-w-xs">
            <span class="mx-auto mb-4 grid size-12 place-items-center rounded-xl border bg-muted/50 text-muted-foreground">
              <BookOpenText size={22} aria-hidden="true" />
            </span>
            <h2 class="text-lg font-semibold">{books.length || podcasts.length ? "打开书库条目" : "书库为空"}</h2>
            <p class="mt-1.5 text-sm text-muted-foreground">
              {books.length || podcasts.length ? "选择一本书或一期播客。" : "导入 EPUB 或添加播客。"}
            </p>
          </div>
        </div>
      {/if}
    </div>
  </div>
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
