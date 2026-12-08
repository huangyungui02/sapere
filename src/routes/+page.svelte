<script lang="ts">
  import { invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { BookOpen, Upload } from "@lucide/svelte";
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
    selected = 0;
    confirmDelete = false;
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

<main class="mx-auto max-w-5xl px-6 py-10">
  <header class="flex flex-wrap items-center justify-between gap-4 border-b pb-5">
    <div class="flex items-center gap-3">
      <BookOpen size={22} aria-hidden="true" />
      <h1 class="text-xl font-semibold">EPUB 章节预览</h1>
    </div>
    <input
      id="preview-epub"
      type="file"
      accept=".epub,application/epub+zip"
      class="peer sr-only"
      disabled={!!pending}
      onchange={chooseEpub}
    />
    <label
      for="preview-epub"
      class="inline-flex cursor-pointer items-center gap-2 rounded-md bg-primary px-4 py-2 text-sm font-medium text-primary-foreground peer-focus-visible:outline-2 peer-focus-visible:outline-offset-2 peer-disabled:cursor-wait peer-disabled:opacity-50"
    >
      <Upload size={16} aria-hidden="true" />
      导入 EPUB
    </label>
  </header>

  {#if pending}
    <p class="pt-5 text-sm text-muted-foreground" role="status">{pending}</p>
  {/if}
  {#if notice}
    <p class="pt-5 text-sm text-destructive" role="alert">{notice}</p>
  {/if}

  {#if books.length}
    <nav class="mt-5 flex flex-wrap gap-2" aria-label="书库">
      {#each books as book (book.book_id)}
        <button
          type="button"
          class="rounded-md border px-3 py-1.5 text-sm hover:bg-muted aria-[current=true]:bg-muted aria-[current=true]:font-medium"
          aria-current={preview?.book_id === book.book_id ? "true" : undefined}
          disabled={!!pending}
          onclick={() => openBook(book.book_id)}
        >{book.title}</button>
      {/each}
    </nav>
  {/if}

  {#if preview && chapter}
    <section class="pt-6" aria-label="书籍章节">
      <div class="flex flex-wrap items-center justify-between gap-3">
        <h2 class="text-2xl font-semibold">{preview.title}</h2>
        {#if confirmDelete}
          <div class="flex items-center gap-2">
            <button type="button" class="rounded-md border px-3 py-1.5 text-sm" disabled={!!pending}
              onclick={() => (confirmDelete = false)}>取消</button>
            <button type="button" class="rounded-md border px-3 py-1.5 text-sm text-destructive"
              disabled={!!pending} onclick={() => preview && deleteBook(preview.book_id)}>确认删除</button>
          </div>
        {:else}
          <button type="button" class="rounded-md border px-3 py-1.5 text-sm text-destructive"
            disabled={!!pending} onclick={() => (confirmDelete = true)}>删除书籍</button>
        {/if}
      </div>
      <p class="mt-1 text-sm text-muted-foreground">
        {#if preview.authors.length}{preview.authors.join("、")} · {/if}{preview.chapters.length} 个章节
      </p>
      <div class="mt-4 flex flex-wrap items-center gap-x-3 gap-y-2">
        {#if analyzedCount < preview.chapters.length}
          <Button
            variant="outline"
            size="sm"
            disabled={!!pending || confirmDelete}
            aria-describedby="gemini-details"
            onclick={() => preview && analyzeChapters(preview)}
          >{analyzedCount ? "继续提炼" : "提炼章节"}</Button>
          <p id="gemini-details" class="text-sm text-muted-foreground">
            点击后，待提炼章节的文本会发送给 Gemini。
          </p>
        {:else}
          <p class="text-sm text-muted-foreground">全部章节已分析</p>
        {/if}
      </div>

      <div class="mt-6 grid min-w-0 gap-6 md:grid-cols-[14rem_minmax(0,1fr)]">
        <nav class="flex max-h-[65vh] flex-col gap-1 overflow-y-auto" aria-label="章节">
          {#each preview.chapters as item (item.number)}
            <button
              type="button"
              class="block w-full rounded-md px-3 py-2 text-left text-sm hover:bg-muted aria-[current=true]:bg-muted aria-[current=true]:font-medium"
              aria-current={item.number === chapter.number ? "true" : undefined}
              onclick={() => (selected = item.number - 1)}
            >{item.title}</button>
          {/each}
        </nav>
        <section class="min-w-0 rounded-lg border p-5" aria-label={chapter.title}>
          {#if chapter.analysis}
            <div class="mb-5 border-b pb-4 text-sm">
              {#if chapter.analysis.is_substantive}
                <h3 class="mb-2 font-semibold">核心内容</h3>
                <p class="whitespace-pre-wrap leading-relaxed wrap-anywhere">{chapter.analysis.summary}</p>
              {:else}
                <p class="text-muted-foreground">非正文</p>
              {/if}
            </div>
          {/if}
          <div class="mb-3 flex items-center justify-between gap-3">
            <h3 class="font-semibold">{showSource ? "Markdown 源码" : "章节预览"}</h3>
            <button
              type="button"
              class="rounded-md border px-3 py-1.5 text-sm hover:bg-muted"
              onclick={() => (showSource = !showSource)}
            >{showSource ? "查看预览" : "查看 Markdown"}</button>
          </div>
          {#if showSource}
            <pre class="max-h-[65vh] overflow-y-auto whitespace-pre-wrap [overflow-wrap:anywhere] text-sm leading-relaxed">{chapter.markdown}</pre>
          {:else}
            <article class="typeset max-h-[65vh] overflow-y-auto text-sm">
              <!-- eslint-disable-next-line svelte/no-at-html-tags -->
              {@html renderedHtml}
            </article>
          {/if}
        </section>
      </div>
    </section>
  {:else if !pending && !notice}
    <p class="pt-8 text-muted-foreground">
      {books.length ? "从书库选择一本书查看章节。" : "导入 EPUB，将章节和图片保存到本地书库。"}
    </p>
  {/if}
</main>
