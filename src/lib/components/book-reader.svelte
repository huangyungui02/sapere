<script lang="ts">
  import { CodeXml, List, Sparkles, Trash2 } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { renderMarkdown } from "#lib/markdown.js";
  import type { BookPreview } from "#lib/types.js";

  let {
    book,
    selected = $bindable<number | null>(null),
    busy,
    onAnalyze,
    onDelete,
  }: {
    book: BookPreview;
    selected: number | null;
    busy: boolean;
    onAnalyze: (book: BookPreview) => void;
    onDelete: (bookId: string) => void;
  } = $props();

  let showSource = $state(false);
  let confirmDelete = $state(false);
  let reader = $state<HTMLElement>();

  const chapter = $derived(selected === null ? undefined : book.chapters[selected]);
  const analyzedCount = $derived(book.chapters.filter((item) => item.analysis).length);
  const hasSummaries = $derived(
    book.chapters.some((item) => item.analysis?.is_substantive && item.analysis.summary.trim()),
  );
  const canSummarize = $derived(
    !book.summary && analyzedCount === book.chapters.length && hasSummaries,
  );
  const pointGroups = $derived(
    book.chapters.flatMap((item, index) => {
      const points = item.analysis?.points;
      return points?.length ? [{ number: item.number, title: item.title, index, points }] : [];
    }),
  );
  const renderedHtml = $derived(
    chapter && !showSource ? renderMarkdown(chapter.markdown, book.directory) : "",
  );

  function selectChapter(index: number | null) {
    selected = index;
    reader?.scrollTo(0, 0);
  }
</script>

{#snippet pointList(points: string[], className: string)}
  <ul class={["flex list-disc flex-col ps-5 wrap-anywhere marker:text-muted-foreground", className]}>
    {#each points as point, index (`${index}:${point}`)}
      <li>{point}</li>
    {/each}
  </ul>
{/snippet}

<div class="grid min-h-0 flex-1 grid-cols-1 grid-rows-[minmax(0,1fr)] lg:grid-cols-[14rem_minmax(0,1fr)] xl:grid-cols-[16rem_minmax(0,1fr)]">
  <aside class="hidden min-h-0 min-w-0 flex-col border-r bg-muted/35 lg:flex" aria-labelledby="contents-title">
    <div class="flex h-14 shrink-0 items-center justify-between px-4">
      <h2 id="contents-title" class="flex items-center gap-2 text-sm font-semibold">
        <List size={16} aria-hidden="true" class="text-muted-foreground" />
        章节目录
      </h2>
      <span class="text-xs tabular-nums text-muted-foreground">{book.chapters.length} 章</span>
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
        {#each book.chapters as item, index (item.number)}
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

  <div class="flex min-h-0 min-w-0 flex-col overflow-hidden">
    <div class="shrink-0 border-b px-4 py-3 sm:px-6">
      <div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2.5">
        <div class="min-w-0 grow basis-full sm:basis-40">
          <h2 class="truncate text-sm font-semibold" title={book.title}>{book.title}</h2>
          <div class="mt-0.5 flex flex-wrap items-center gap-x-2 text-xs text-muted-foreground">
            {#if book.authors.length}
              <span class="truncate" title={book.authors.join("、")}>{book.authors.join("、")}</span>
            {/if}
            {#if book.text_characters}
              <span>约 {book.text_characters.toLocaleString("zh-CN")} 字</span>
            {/if}
            {#if book.ai_chapter_plan != null}
              <span>{book.ai_chapter_plan ? "AI 已选定章节" : "按原书目录切分"}</span>
            {/if}
          </div>
        </div>
        <div class="flex flex-wrap items-center gap-1.5">
          {#if analyzedCount < book.chapters.length || canSummarize}
            <Button
              variant="outline"
              size="sm"
              disabled={busy || confirmDelete}
              aria-describedby="gemini-details"
              onclick={() => onAnalyze(book)}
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
            disabled={busy || confirmDelete}
            onclick={() => !busy && (confirmDelete = true)}
          >
            <Trash2 aria-hidden="true" />
          </Button>
        </div>
      </div>

      {#if confirmDelete}
        <div class="mt-2.5 flex flex-wrap items-center gap-2 rounded-md border px-3 py-2 text-sm">
          <p class="min-w-0 grow">删除这本书及其章节和图片？</p>
          <Button variant="outline" size="sm" disabled={busy} onclick={() => (confirmDelete = false)}>
            取消
          </Button>
          <Button variant="destructive" size="sm" disabled={busy} onclick={() => onDelete(book.book_id)}>
            确认删除
          </Button>
        </div>
      {:else if canSummarize}
        <p id="gemini-details" class="mt-1.5 text-xs text-muted-foreground">
          生成简介时，书名、作者和正文各章的摘要会发送给 Gemini。
        </p>
      {:else if analyzedCount < book.chapters.length}
        <p id="gemini-details" class="mt-1.5 text-xs text-muted-foreground">
          提炼时会将书名、作者和待处理章节的文本发送给 Gemini，之后根据章节摘要生成简介。
        </p>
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
          {#if book.summary}
            <section class="mb-8 border-b pb-7" aria-labelledby="book-summary-title">
              <h4 id="book-summary-title" class="mb-3 text-lg font-semibold">简介</h4>
              <p class="wrap-anywhere whitespace-pre-line text-base/7 sm:text-lg/8">{book.summary}</p>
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
                {analyzedCount === book.chapters.length ? "这本书没有提炼出要点。" : "已提炼的要点会显示在这里。"}
              </p>
            {/each}
          </div>
        {/if}
      </div>
    </section>
  </div>
</div>
