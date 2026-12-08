<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { BookOpen, BookOpenText, CodeXml, LibraryBig, List, Plus, Sparkles, Trash2 } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { renderMarkdown } from "#lib/markdown.js";

  type ChapterAnalysis = { is_substantive: boolean; summary: string };
  type Chapter = { number: number; title: string; markdown: string; analysis: ChapterAnalysis | null };
  type Book = { book_id: string; title: string; authors: string[] };
  type Preview = Book & { directory: string; chapters: Chapter[] };

  let books = $state.raw<Book[]>([]);
  let preview = $state.raw<Preview | null>(null);
  let selected = $state(0);
  let showSource = $state(false);
  let pending = $state("");
  let confirmDelete = $state(false);
  let notice = $state("");
  let epubPicker: HTMLInputElement;
  let reader = $state<HTMLElement>();

  const chapter = $derived(preview?.chapters[selected]);
  const analyzedCount = $derived(preview?.chapters.filter((item) => item.analysis).length ?? 0);
  const renderedHtml = $derived(
    preview && chapter && !showSource
      ? renderMarkdown(chapter.markdown, preview.directory)
      : "",
  );

  onMount(() => {
    if (isTauri()) void run("正在打开书库…", refreshBooks);
  });

  async function refreshBooks() {
    books = await invoke<Book[]>("list_books");
  }

  async function chooseEpub(event: Event) {
    const picker = event.currentTarget as HTMLInputElement;
    const file = picker.files?.[0];
    picker.value = "";
    if (!file || pending) return;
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
    preview = book;
    selectChapter(0);
    confirmDelete = false;
  }

  function selectChapter(index: number) {
    selected = index;
    reader?.scrollTo(0, 0);
  }

  function selectBook(event: Event) {
    const picker = event.currentTarget as HTMLSelectElement;
    const bookId = picker.value;
    picker.value = preview?.book_id ?? "";
    if (bookId) void openBook(bookId);
  }

  async function openBook(bookId: string) {
    await run("正在读取章节…", async () => {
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
    if (pending) return;
    let completed = analyzedCount;
    let currentBook = book;
    await run("正在提炼章节…", async () => {
      for (const item of book.chapters) {
        if (item.analysis) continue;
        pending = `正在分析章节（${completed + 1}/${book.chapters.length}）…`;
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
        } catch (error) {
          const detail = error instanceof Error ? error.message : String(error);
          throw new Error(`「${item.title}」提炼失败。 ${detail}`);
        }
      }
    });
  }

  async function run(message: string, action: () => Promise<void>) {
    pending = message;
    notice = "";
    try {
      await action();
    } catch (error) {
      notice = error instanceof Error ? error.message : String(error);
    } finally {
      pending = "";
    }
  }
</script>

<svelte:head>
  <title>Sapere · EPUB 章节预览</title>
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
    <Button size="sm" disabled={!!pending} onclick={() => epubPicker.click()}>
      <Plus data-icon="inline-start" aria-hidden="true" />
      导入 EPUB
    </Button>
  </header>

  {#if pending || notice}
    <div class="max-h-20 shrink-0 overflow-auto border-b bg-muted/40 px-4 py-2 text-sm sm:px-6">
      {#if pending}
        <p class="text-muted-foreground" role="status">{pending}</p>
      {/if}
      {#if notice}
        <p class="wrap-anywhere text-destructive" role="alert">{notice}</p>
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
      {#if books.length}
        <nav class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-2.5 pb-3" aria-label="书库">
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
        </nav>
      {/if}
    </aside>

    {#if preview && chapter}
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
            {#each preview.chapters as item, index (item.number)}
              <li>
                <Button
                  variant={item.number === chapter.number ? "secondary" : "ghost"}
                  class="h-auto w-full justify-start py-2 text-left whitespace-normal"
                  aria-current={item.number === chapter.number ? "true" : undefined}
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

    <div class={["flex min-h-0 min-w-0 flex-col overflow-hidden", !chapter && "lg:col-span-2"]}>
      {#if books.length || chapter}
        <div class={["flex shrink-0 gap-2.5 border-b bg-muted/35 px-4 py-2 sm:px-6 lg:hidden", !chapter && "md:hidden"]}>
          {#if books.length}
            <label class="flex min-w-0 flex-1 items-center gap-2 md:hidden">
              <span class="shrink-0 text-xs font-medium text-muted-foreground">书库</span>
              <select
                class="h-8 min-w-0 flex-1 truncate rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-2 focus-visible:outline-ring disabled:opacity-50"
                value={preview?.book_id ?? ""}
                disabled={!!pending}
                onchange={selectBook}
              >
                <option value="" disabled>选择书籍</option>
                {#each books as book (book.book_id)}
                  <option value={book.book_id}>{book.title}</option>
                {/each}
              </select>
            </label>
          {/if}
          {#if preview && chapter}
            <label class="flex min-w-0 flex-1 items-center gap-2">
              <span class="shrink-0 text-xs font-medium text-muted-foreground">章节</span>
              <select
                class="h-8 min-w-0 flex-1 truncate rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-2 focus-visible:outline-ring"
                value={selected}
                onchange={(event) => selectChapter(Number(event.currentTarget.value))}
              >
                {#each preview.chapters as item, index (item.number)}
                  <option value={index}>{item.title}</option>
                {/each}
              </select>
            </label>
          {/if}
        </div>
      {/if}

      {#if preview && chapter}
        <div class="shrink-0 border-b px-4 py-3 sm:px-6">
          <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2.5">
            <div class="min-w-0 grow basis-full sm:basis-40">
              <h2 class="truncate text-sm font-semibold" title={preview.title}>{preview.title}</h2>
              {#if preview.authors.length}
                <p class="mt-0.5 truncate text-xs text-muted-foreground" title={preview.authors.join("、")}>
                  {preview.authors.join("、")}
                </p>
              {/if}
            </div>
            <div class="flex flex-wrap items-center gap-1.5">
              {#if analyzedCount < preview.chapters.length}
                <Button
                  variant="outline"
                  size="sm"
                  disabled={!!pending || confirmDelete}
                  aria-describedby="gemini-details"
                  onclick={() => preview && analyzeChapters(preview)}
                >
                  <Sparkles data-icon="inline-start" aria-hidden="true" />
                  {analyzedCount ? "继续提炼" : "提炼章节"}
                </Button>
              {/if}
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
              <Button
                variant="ghost"
                size="icon-sm"
                aria-label="删除书籍"
                title="删除书籍"
                disabled={!!pending || confirmDelete}
                onclick={() => (confirmDelete = true)}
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
          {:else if analyzedCount < preview.chapters.length}
            <p id="gemini-details" class="mt-1.5 text-xs text-muted-foreground">点击提炼后，待处理章节的文本会发送给 Gemini。</p>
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
              {chapter.title}
            </h3>
            {#if chapter.analysis?.is_substantive}
              <aside class="mb-7 rounded-xl border bg-muted/40 px-4 py-4 sm:px-5" aria-label="核心内容">
                <h4 class="mb-2 flex items-center gap-2 text-sm font-semibold">
                  <Sparkles size={15} class="text-muted-foreground" aria-hidden="true" />
                  核心内容
                </h4>
                <p class="text-sm leading-relaxed wrap-anywhere whitespace-pre-wrap">{chapter.analysis.summary}</p>
              </aside>
            {:else if chapter.analysis}
              <p class="mb-6 text-sm text-muted-foreground">非正文</p>
            {/if}

            {#if showSource}
              <pre class="rounded-lg border bg-muted/40 p-4 text-sm leading-relaxed wrap-anywhere whitespace-pre-wrap">{chapter.markdown}</pre>
            {:else}
              <article class="typeset wrap-anywhere text-[0.9375rem] sm:text-base">
                <!-- eslint-disable-next-line svelte/no-at-html-tags -->
                {@html renderedHtml}
              </article>
            {/if}
          </div>
        </section>
      {:else}
        <div class="grid min-h-0 flex-1 place-items-center overflow-auto p-6 text-center">
          <div class="max-w-xs">
            <span class="mx-auto mb-4 grid size-12 place-items-center rounded-xl border bg-muted/50 text-muted-foreground">
              <BookOpenText size={22} aria-hidden="true" />
            </span>
            <h2 class="text-lg font-semibold">{books.length ? "打开一本书" : "书库为空"}</h2>
            <p class="mt-1.5 text-sm text-muted-foreground">
              {books.length ? "从书库选一本书开始阅读。" : "导入 EPUB 开始阅读。"}
            </p>
          </div>
        </div>
      {/if}
    </div>
  </div>
</main>
