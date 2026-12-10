<script lang="ts">
  import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { BookOpen, BookOpenText, CodeXml, Eye, EyeOff, LibraryBig, List, Plus, Podcast, Settings, Sparkles, Trash2 } from "@lucide/svelte";
  import PodcastEpisode, { type PodcastItem } from "#lib/components/podcast-episode.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { renderMarkdown } from "#lib/markdown.js";

  type ChapterAnalysis = { is_substantive: boolean; points: string[]; summary: string };
  type Chapter = { number: number; title: string; markdown: string; analysis: ChapterAnalysis | null };
  type Book = { book_id: string; title: string; authors: string[] };
  type Preview = Book & {
    directory: string;
    chapters: Chapter[];
    summary: string | null;
    text_characters: number | null;
    ai_chapter_plan: boolean | null;
  };

  type TranscribeProgress =
    | { stage: "downloading"; bytes: number; total: number | null }
    | { stage: "splitting"; chunks: number }
    | { stage: "transcribing"; completed: number; total: number };
  type SettingsView = {
    has_saved_gemini_api_key: boolean;
    masked_gemini_api_key: string | null;
    has_env_gemini_api_key: boolean;
  };

  let books = $state.raw<Book[]>([]);
  let podcasts = $state.raw<PodcastItem[]>([]);
  let settings = $state.raw<SettingsView | null>(null);
  let preview = $state.raw<Preview | null>(null);
  let podcast = $state.raw<PodcastItem | null>(null);
  let selected = $state<number | null>(null);
  let showSource = $state(false);
  let pending = $state<string | null>(null);
  let confirmDelete = $state(false);
  let notice = $state("");
  let showPodcastAudio = $state(false);
  let podcastUrl = $state("");
  let showSettings = $state(false);
  let geminiApiKeyInput = $state("");
  let showApiKey = $state(false);
  let settingsSavedNote = $state("");
  let epubPicker: HTMLInputElement;
  let reader = $state<HTMLElement>();

  const chapter = $derived(selected === null ? undefined : preview?.chapters[selected]);
  const analyzedCount = $derived(preview?.chapters.filter((item) => item.analysis).length ?? 0);
  const canSummarize = $derived(
    preview && !preview.summary && analyzedCount === preview.chapters.length && hasChapterSummaries(preview),
  );
  const pointGroups = $derived(preview?.chapters.flatMap((item, index) => {
    const points = item.analysis?.points;
    return points?.length ? [{ number: item.number, title: item.title, index, points }] : [];
  }) ?? []);
  const renderedHtml = $derived(
    preview && chapter && !showSource
      ? renderMarkdown(chapter.markdown, preview.directory)
      : "",
  );

  onMount(() => {
    if (isTauri()) {
      void run("正在打开书库…", async () => {
        await Promise.all([refreshBooks(), refreshPodcasts(), refreshSettings()]);
      });
    }
  });

  async function refreshBooks() {
    books = await invoke<Book[]>("list_books");
  }

  async function refreshPodcasts() {
    podcasts = await invoke<PodcastItem[]>("list_podcasts");
  }

  async function refreshSettings() {
    settings = await invoke<SettingsView>("get_settings");
  }

  async function saveApiKey(event: SubmitEvent) {
    event.preventDefault();
    const key = geminiApiKeyInput.trim();
    if (!key || pending !== null) return;
    if (!isTauri()) {
      notice = "请在 Sapere 桌面应用中修改设置。";
      return;
    }
    await run("正在保存设置…", async () => {
      settings = await invoke<SettingsView>("save_gemini_api_key", { apiKey: key });
      geminiApiKeyInput = "";
      showApiKey = false;
      settingsSavedNote = "已保存 Gemini API Key。";
    });
  }

  async function clearApiKey() {
    if (pending !== null) return;
    if (!isTauri()) {
      notice = "请在 Sapere 桌面应用中修改设置。";
      return;
    }
    await run("正在清除已保存的 API Key…", async () => {
      settings = await invoke<SettingsView>("save_gemini_api_key", { apiKey: "" });
      geminiApiKeyInput = "";
      settingsSavedNote = "已清除已保存的 Gemini API Key。";
    });
  }

  async function importPodcast(event: SubmitEvent) {
    event.preventDefault();
    const url = podcastUrl.trim();
    if (!url || pending !== null) return;
    if (!isTauri()) {
      notice = "请在 Sapere 桌面应用中添加播客。";
      return;
    }
    await loadPodcast({ url });
  }

  async function loadPodcast(source: { url: string } | { episodeId: string }) {
    const importing = "url" in source;
    await run(importing ? "正在读取小宇宙单集…" : "正在打开播客…", async () => {
      const command = importing ? "import_podcast" : "open_podcast";
      showPodcast(await invoke<PodcastItem>(command, source));
      if (importing) {
        showPodcastAudio = false;
        podcastUrl = "";
        await refreshPodcasts();
      }
    });
  }

  async function transcribePodcast(episode: PodcastItem) {
    await run("正在准备转录播客…", async () => {
      const progress = new Channel<TranscribeProgress>((update) => {
        if (update.stage === "downloading") {
          const downloaded = (update.bytes / 1_000_000).toFixed(1);
          const size = update.total ? `${downloaded} / ${(update.total / 1_000_000).toFixed(1)} MB` : `${downloaded} MB`;
          pending = `正在下载播客音频… ${size}`;
        } else if (update.stage === "splitting") {
          pending = `正在切分音频（已切分 ${update.chunks} 段）…`;
        } else {
          pending = `正在转录播客（已完成 ${update.completed}/${update.total} 段）…`;
        }
      });
      const updated = await invoke<PodcastItem>("transcribe_podcast", {
        episodeId: episode.episode_id,
        progress,
      });
      showPodcast(updated);
      await refreshPodcasts();
    });
  }

  function showPodcast(episode: PodcastItem) {
    podcast = episode;
    preview = null;
    confirmDelete = false;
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
      showBook(await invoke<Preview>("import_epub", await file.arrayBuffer(), {
        headers: { "x-epub-filename": encodeURIComponent(file.name) },
      }));
      await refreshBooks();
    });
  }

  function showBook(book: Preview) {
    podcast = null;
    preview = book;
    selectChapter(book.summary || book.chapters.some((item) => item.analysis?.points.length) ? null : 0);
    confirmDelete = false;
  }

  function hasChapterSummaries(book: Preview) {
    return book.chapters.some((item) => item.analysis?.is_substantive && item.analysis.summary.trim());
  }

  function selectChapter(index: number | null) {
    selected = index;
    reader?.scrollTo(0, 0);
  }

  function selectLibraryItem(event: Event) {
    const picker = event.currentTarget as HTMLSelectElement;
    const [kind, id] = picker.value.split(":");
    picker.value = librarySelection;
    if (kind === "book") void openBook(id);
    if (kind === "podcast") void loadPodcast({ episodeId: id });
  }

  const librarySelection = $derived(preview ? `book:${preview.book_id}` : podcast ? `podcast:${podcast.episode_id}` : "");

  async function openBook(bookId: string) {
    await run("", async () => {
      showBook(await invoke<Preview>("open_book", { bookId }));
    });
  }

  async function deleteBook(bookId: string) {
    await run("正在删除书籍…", async () => {
      await invoke("delete_book", { bookId });
      preview = null;
      confirmDelete = false;
      await refreshBooks();
    });
  }

  async function analyzeChapters(book: Preview) {
    const chapters = book.chapters.filter((item) => !item.analysis);
    await run(chapters.length ? "正在提炼章节…" : "正在生成简介…", async () => {
      selectChapter(null);
      const failures: string[] = [];
      let currentBook = book;
      let completed = book.chapters.length - chapters.length;
      const progress = () => `正在提炼章节（已完成 ${completed}/${book.chapters.length}）…`;
      if (chapters.length) pending = progress();

      await Promise.all(chapters.map(async (item) => {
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
      }));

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

{#snippet pointList(points: string[], className: string)}
  <ul class={["flex list-disc flex-col ps-5 wrap-anywhere marker:text-muted-foreground", className]}>
    {#each points as point, index (`${index}:${point}`)}
      <li>{point}</li>
    {/each}
  </ul>
{/snippet}

<svelte:head>
  <title>Sapere</title>
</svelte:head>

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
        aria-controls="podcast-audio"
        aria-expanded={showPodcastAudio}
        onclick={() => {
          showPodcastAudio = !showPodcastAudio;
          if (showPodcastAudio) showSettings = false;
        }}
      >
        <Podcast data-icon="inline-start" aria-hidden="true" />
        添加播客
      </Button>
      <Button
        variant="outline"
        size="sm"
        aria-controls="app-settings"
        aria-expanded={showSettings}
        onclick={() => {
          showSettings = !showSettings;
          if (showSettings) {
            showPodcastAudio = false;
            settingsSavedNote = "";
          }
        }}
      >
        <Settings data-icon="inline-start" aria-hidden="true" />
        设置
      </Button>
    </div>
  </header>

  <section id="podcast-audio" aria-labelledby="podcast-link-label" hidden={!showPodcastAudio} class="shrink-0 border-b px-4 py-3 sm:px-6">
    <form onsubmit={importPodcast} class="flex max-w-2xl flex-col gap-2">
      <label id="podcast-link-label" for="podcast-link" class="text-sm font-medium">小宇宙单集链接</label>
      <div class="flex items-center gap-2">
        <Input
          id="podcast-link"
          type="url"
          placeholder="https://www.xiaoyuzhoufm.com/episode/…"
          bind:value={podcastUrl}
          disabled={!!pending}
          required
        />
        <Button type="submit" disabled={!!pending || !podcastUrl.trim()}>添加到书库</Button>
      </div>
    </form>
  </section>

  <section id="app-settings" aria-labelledby="gemini-key-label" hidden={!showSettings} class="shrink-0 border-b px-4 py-3 sm:px-6">
    <form onsubmit={saveApiKey} class="flex max-w-2xl flex-col gap-2">
      <div class="flex flex-wrap items-baseline justify-between gap-2">
        <label id="gemini-key-label" for="gemini-api-key" class="text-sm font-medium">Gemini API Key</label>
        <span class="text-xs text-muted-foreground">
          {#if settings?.has_saved_gemini_api_key}
            已保存：{settings.masked_gemini_api_key}（优先于环境变量）
          {:else if settings?.has_env_gemini_api_key}
            当前使用环境变量 GEMINI_API_KEY
          {:else}
            尚未配置（用于 AI 选章、章节提炼与播客转录）
          {/if}
        </span>
      </div>
      <div class="flex items-center gap-2">
        <div class="relative min-w-0 flex-1">
          <Input
            id="gemini-api-key"
            type={showApiKey ? "text" : "password"}
            placeholder={settings?.has_saved_gemini_api_key ? "输入新的 Gemini API Key 以覆盖…" : "输入 Gemini API Key（AIza…）"}
            bind:value={geminiApiKeyInput}
            disabled={!!pending}
            autocomplete="off"
            class="pr-9"
          />
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label={showApiKey ? "隐藏 API Key" : "显示 API Key"}
            class="absolute top-1/2 right-1 -translate-y-1/2"
            onclick={() => (showApiKey = !showApiKey)}
          >
            {#if showApiKey}
              <EyeOff size={15} aria-hidden="true" />
            {:else}
              <Eye size={15} aria-hidden="true" />
            {/if}
          </Button>
        </div>
        <Button type="submit" disabled={!!pending || !geminiApiKeyInput.trim()}>保存</Button>
        {#if settings?.has_saved_gemini_api_key}
          <Button type="button" variant="outline" disabled={!!pending} onclick={clearApiKey}>清除</Button>
        {/if}
      </div>
      {#if settingsSavedNote}
        <p role="status" class="text-xs text-muted-foreground">{settingsSavedNote}</p>
      {/if}
    </form>
  </section>

  {#if pending || notice}
    <div class="max-h-20 shrink-0 overflow-auto border-b bg-muted/40 px-4 py-2 text-sm sm:px-6">
      {#if pending}
        <p class="text-muted-foreground" role="status">{pending}</p>
      {/if}
      {#if notice}
        <p class="wrap-anywhere whitespace-pre-line text-destructive" role="alert">{notice}</p>
      {/if}
    </div>
  {/if}

  <div class="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)] md:grid-cols-[12rem_minmax(0,1fr)] lg:grid-cols-[12rem_14rem_minmax(0,1fr)] xl:grid-cols-[13rem_16rem_minmax(0,1fr)]">
    <aside class="hidden min-h-0 min-w-0 flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground md:flex" aria-labelledby="library-title">
      <div class="flex h-14 shrink-0 items-center justify-between px-4">
        <h2 id="library-title" class="flex items-center gap-2 text-sm font-semibold">
          <LibraryBig size={15} aria-hidden="true" class="text-muted-foreground" />
          书库
        </h2>
        {#if books.length}
          <span class="text-xs tabular-nums text-muted-foreground">{books.length} 本</span>
        {/if}
      </div>
      {#if books.length || podcasts.length}
        <nav class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-2.5 pb-3" aria-label="书库">
          {#if books.length}
            <ul class="flex flex-col gap-1">
              {#each books as book (book.book_id)}
                <li>
                  <Button
                    variant={preview?.book_id === book.book_id ? "secondary" : "ghost"}
                    class="h-auto w-full items-start justify-start gap-2.5 py-2.5 text-left whitespace-normal"
                    aria-current={preview?.book_id === book.book_id ? "true" : undefined}
                    title={book.title}
                    disabled={!!pending}
                    onclick={() => openBook(book.book_id)}
                  >
                    <BookOpen class="mt-0.5 text-muted-foreground" data-icon="inline-start" aria-hidden="true" />
                    <span class="min-w-0 flex-1">
                      <span class="line-clamp-2 wrap-anywhere">{book.title}</span>
                      {#if book.authors.length}
                        <span class="mt-0.5 block truncate text-xs font-normal text-muted-foreground">{book.authors.join("、")}</span>
                      {/if}
                    </span>
                  </Button>
                </li>
              {/each}
            </ul>
          {/if}
          {#if podcasts.length}
            <h3 class="px-2.5 pt-2 pb-1.5 text-xs font-medium text-muted-foreground">播客</h3>
            <ul class="flex flex-col gap-1">
              {#each podcasts as episode (episode.episode_id)}
                <li>
                  <Button
                    variant={podcast?.episode_id === episode.episode_id ? "secondary" : "ghost"}
                    class="h-auto w-full items-start justify-start gap-2.5 py-2.5 text-left whitespace-normal"
                    aria-current={podcast?.episode_id === episode.episode_id ? "true" : undefined}
                    title={episode.title}
                    disabled={!!pending}
                    onclick={() => loadPodcast({ episodeId: episode.episode_id })}
                  >
                    <Podcast class="mt-0.5 text-muted-foreground" data-icon="inline-start" aria-hidden="true" />
                    <span class="min-w-0 flex-1">
                      <span class="line-clamp-2 wrap-anywhere">{episode.title}</span>
                      {#if episode.author || episode.show_title}
                        <span class="mt-0.5 block truncate text-xs font-normal text-muted-foreground">{episode.author || episode.show_title}</span>
                      {/if}
                    </span>
                  </Button>
                </li>
              {/each}
            </ul>
          {/if}
        </nav>
      {/if}
    </aside>

    {#if preview}
      <aside class="hidden min-h-0 min-w-0 flex-col border-r bg-muted/35 lg:flex" aria-labelledby="contents-title">
        <div class="flex h-14 shrink-0 items-center justify-between px-4">
          <h2 id="contents-title" class="flex items-center gap-2 text-sm font-semibold">
            <List size={16} aria-hidden="true" class="text-muted-foreground" />
            章节目录
          </h2>
          <span class="text-xs tabular-nums text-muted-foreground">{preview.chapters.length} 章</span>
        </div>
        <nav class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-2.5 pb-3" aria-label="章节">
          <ul class="flex flex-col gap-1">
            <li>
              <Button
                variant={selected === null ? "secondary" : "ghost"}
                class="w-full justify-start"
                aria-current={selected === null ? "true" : undefined}
                onclick={() => selectChapter(null)}
              >
                <Sparkles data-icon="inline-start" aria-hidden="true" />
                全书概览
              </Button>
            </li>
            {#each preview.chapters as item, index (item.number)}
              <li>
                <Button
                  variant={item.number === chapter?.number ? "secondary" : "ghost"}
                  class="h-auto w-full justify-start py-2 text-left whitespace-normal"
                  aria-current={item.number === chapter?.number ? "true" : undefined}
                  title={item.title}
                  onclick={() => selectChapter(index)}
                >
                  <span class="line-clamp-2 wrap-anywhere">{item.title}</span>
                </Button>
              </li>
            {/each}
          </ul>
        </nav>
      </aside>
    {/if}

    <div class={["flex min-h-0 min-w-0 flex-col overflow-hidden", !preview && "lg:col-span-2"]}>
      {#if books.length || podcasts.length || preview}
        <div class={["flex shrink-0 gap-2.5 border-b bg-muted/35 px-4 py-2 sm:px-6 lg:hidden", !preview && "md:hidden"]}>
          {#if books.length || podcasts.length}
            <label class="flex min-w-0 flex-1 items-center gap-2 md:hidden">
              <span class="shrink-0 text-xs font-medium text-muted-foreground">书库</span>
              <select
                class="h-8 min-w-0 flex-1 truncate rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-2 focus-visible:outline-ring disabled:opacity-50"
                value={librarySelection}
                disabled={!!pending}
                onchange={selectLibraryItem}
              >
                <option value="" disabled>选择书籍或播客</option>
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
          {/if}
          {#if preview}
            <label class="flex min-w-0 flex-1 items-center gap-2">
              <span class="shrink-0 text-xs font-medium text-muted-foreground">章节</span>
              <select
                class="h-8 min-w-0 flex-1 truncate rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-2 focus-visible:outline-ring"
                value={selected ?? ""}
                onchange={(event) => {
                  const value = event.currentTarget.value;
                  selectChapter(value === "" ? null : Number(value));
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

      {#if preview}
        <div class="shrink-0 border-b px-4 py-3 sm:px-6">
          <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2.5">
            <div class="min-w-0 grow basis-full sm:basis-40">
              <h2 class="truncate text-sm font-semibold" title={preview.title}>{preview.title}</h2>
              <div class="mt-0.5 flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
                {#if preview.authors.length}
                  <span class="truncate" title={preview.authors.join("、")}>{preview.authors.join("、")}</span>
                {/if}
                {#if preview.text_characters}
                  <span>约 {preview.text_characters.toLocaleString("zh-CN")} 字</span>
                {/if}
                {#if preview.ai_chapter_plan != null}
                  <span>{preview.ai_chapter_plan ? "AI 已选定章节" : "按原书目录切分"}</span>
                {/if}
              </div>
            </div>
            <div class="flex flex-wrap items-center gap-1.5">
              {#if analyzedCount < preview.chapters.length || canSummarize}
                <Button
                  variant="outline"
                  size="sm"
                  disabled={!!pending || confirmDelete}
                  aria-describedby="gemini-details"
                  onclick={() => preview && analyzeChapters(preview)}
                >
                  <Sparkles data-icon="inline-start" aria-hidden="true" />
                  {canSummarize ? "生成简介" : analyzedCount ? "继续提炼" : "提炼章节"}
                </Button>
              {/if}
              {#if chapter}
                <Button
                  variant="ghost"
                  size="sm"
                  onclick={() => {
                    showSource = !showSource;
                    reader?.scrollTo(0, 0);
                  }}
                >
                  <CodeXml data-icon="inline-start" aria-hidden="true" />
                  {showSource ? "查看预览" : "查看 Markdown"}
                </Button>
              {/if}
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label="删除书籍"
                title="删除书籍"
                disabled={!!pending || confirmDelete}
                onclick={() => pending === null && (confirmDelete = true)}
              >
                <Trash2 aria-hidden="true" />
              </Button>
            </div>
          </div>
          {#if confirmDelete}
            <div class="mt-2.5 flex flex-wrap items-center gap-2 rounded-md border px-3 py-2 text-sm">
              <p class="min-w-0 grow">删除这本书及其章节和图片？</p>
              <Button variant="outline" size="sm" disabled={!!pending} onclick={() => (confirmDelete = false)}>
                取消
              </Button>
              <Button variant="destructive" size="sm" disabled={!!pending} onclick={() => preview && deleteBook(preview.book_id)}>
                确认删除
              </Button>
            </div>
          {:else if canSummarize}
            <p id="gemini-details" class="mt-1.5 text-xs text-muted-foreground">生成简介时，书名、作者和正文各章的摘要会发送给 Gemini。</p>
          {:else if analyzedCount < preview.chapters.length}
            <p id="gemini-details" class="mt-1.5 text-xs text-muted-foreground">提炼时会将书名、作者和待处理章节的文本发送给 Gemini，之后根据章节摘要生成简介。</p>
          {:else}
            <p class="mt-1.5 text-xs text-muted-foreground">全部章节已分析</p>
          {/if}
        </div>

        <!-- svelte-ignore a11y_no_noninteractive_tabindex (The independent reader must be keyboard-scrollable.) -->
        <section
          bind:this={reader}
          aria-labelledby="chapter-title"
          tabindex="0"
          class="min-h-0 flex-1 overflow-auto overscroll-contain outline-none [overflow-anchor:none] focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
        >
          <div class="mx-auto max-w-3xl px-5 pt-7 pb-12 sm:px-10 sm:pt-10">
            <h3 id="chapter-title" class="mb-6 wrap-anywhere text-2xl font-semibold tracking-tight sm:text-3xl">
              {chapter?.title ?? "全书概览"}
            </h3>
            {#if chapter}
              {#if chapter.analysis?.points.length}
                <aside class="mb-7 rounded-xl border bg-muted/40 px-4 py-4 sm:px-5" aria-labelledby="chapter-points-title">
                  <h4 id="chapter-points-title" class="mb-2 flex items-center gap-2 text-sm font-semibold">
                    <Sparkles size={15} class="text-muted-foreground" aria-hidden="true" />
                    核心要点
                  </h4>
                  {@render pointList(chapter.analysis.points, "gap-2 text-sm leading-relaxed")}
                </aside>
              {:else if chapter.analysis?.is_substantive === false}
                <p class="mb-6 text-sm text-muted-foreground">非正文</p>
              {/if}
              {#if chapter.analysis?.summary}
                <details class="mb-7 rounded-lg border px-4 py-3 text-sm">
                  <summary class="cursor-pointer font-medium">章节摘要</summary>
                  <p class="mt-3 leading-relaxed wrap-anywhere">{chapter.analysis.summary}</p>
                </details>
              {/if}

              {#if showSource}
                <pre class="rounded-lg border bg-muted/40 p-4 text-sm leading-relaxed wrap-anywhere whitespace-pre-wrap">{chapter.markdown}</pre>
              {:else}
                <article class="typeset wrap-anywhere text-[0.9375rem] sm:text-base">
                  <!-- eslint-disable-next-line svelte/no-at-html-tags -->
                  {@html renderedHtml}
                </article>
              {/if}
            {:else}
              {#if preview.summary}
                <section class="mb-8 border-b pb-7" aria-labelledby="book-summary-title">
                  <h4 id="book-summary-title" class="mb-3 text-lg font-semibold">简介</h4>
                  <p class="wrap-anywhere whitespace-pre-line text-base/7 sm:text-lg/8">{preview.summary}</p>
                </section>
              {/if}
              <h4 class="mb-4 text-lg font-semibold">全书要点</h4>
              <div class="flex flex-col gap-6">
                {#each pointGroups as group (group.number)}
                  <section class="flex flex-col gap-3 border-b pb-5 last:border-b-0" aria-labelledby={`points-${group.number}`}>
                    <h5 id={`points-${group.number}`}>
                      <Button
                        variant="link"
                        class="h-auto max-w-full justify-start px-0 text-left wrap-anywhere whitespace-normal"
                        onclick={() => {
                          selectChapter(group.index);
                          reader?.focus({ preventScroll: true });
                        }}
                      >
                        <span class="text-base/6 font-semibold sm:text-lg/7">{group.title}</span>
                      </Button>
                    </h5>
                    {@render pointList(group.points, "gap-3 text-base/7 sm:text-lg/8")}
                  </section>
                {:else}
                  <p class="text-sm text-muted-foreground">
                    {analyzedCount === preview.chapters.length ? "这本书没有提炼出要点。" : "已提炼的要点会显示在这里。"}
                  </p>
                {/each}
              </div>
            {/if}
          </div>
        </section>
      {:else if podcast}
        {#key podcast.episode_id}
          <PodcastEpisode
            episode={podcast}
            loading={!!pending}
            onTranscribe={() => podcast && transcribePodcast(podcast)}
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
