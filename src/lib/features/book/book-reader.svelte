<script lang="ts">
  import { Sparkles } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import ReaderLayout from "#lib/components/reader-layout.svelte";
  import { renderChapterMarkdown } from "#lib/features/markdown/chapter-markdown.js";
  import type { BookPreview, GeminiModelInfo } from "#lib/types.js";

  let {
    book,
    models,
    selected = $bindable<number | null>(null),
    busy,
    onAnalyze,
  }: {
    book: BookPreview;
    models: GeminiModelInfo[];
    selected: number | null;
    busy: boolean;
    onAnalyze: (book: BookPreview) => void;
  } = $props();

  let reader = $state<HTMLElement>();

  const chapter = $derived(selected === null ? undefined : book.chapters[selected]);
  const analyzedCount = $derived(book.chapters.filter((item) => item.analysis).length);
  const hasSummaries = $derived(
    book.chapters.some((item) => item.analysis?.summary),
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
    chapter ? renderChapterMarkdown(chapter.markdown, book.directory) : "",
  );
  const hideChapterHeading = $derived(
    Boolean(chapter && markdownStartsWithTitle(chapter.markdown, chapter.title)),
  );

  function normalizeHeadingText(text: string): string {
    return text
      .replace(/^[#>*_\-\s]+/gm, "")
      .replace(/[*_`~]/g, "")
      .replace(/[\s\u3000]+/g, "")
      .toLowerCase();
  }

  function markdownStartsWithTitle(markdown: string, title: string): boolean {
    const normalizedTitle = normalizeHeadingText(title);
    if (!normalizedTitle) return false;
    const leading = markdown.trimStart().slice(0, Math.max(title.length * 4, 160));
    return normalizeHeadingText(leading).startsWith(normalizedTitle);
  }

  $effect(() => {
    void selected;
    reader?.scrollTo(0, 0);
  });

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

<ReaderLayout
  title={chapter?.title ?? "全书概览"}
  hideHeading={hideChapterHeading}
  points={chapter?.analysis?.points}
  source={chapter ? { kind: "chapter", book_id: book.book_id, number: chapter.number } : undefined}
  {models}
  bind:scrollArea={reader}
>
  {#if chapter}
    {#if chapter.analysis?.summary}
      <details class="rounded-lg border px-4 py-3 text-sm">
        <summary class="cursor-pointer font-medium">章节摘要</summary>
        <p class="mt-3 leading-relaxed wrap-anywhere">{chapter.analysis.summary}</p>
      </details>
    {/if}

    <article class="typeset wrap-anywhere text-[0.9375rem] sm:text-base">
      <!-- eslint-disable-next-line svelte/no-at-html-tags -->
      {@html renderedHtml}
    </article>
  {:else}
    {#if analyzedCount < book.chapters.length || canSummarize}
      <div>
        <Button variant="outline" size="sm" disabled={busy} onclick={() => onAnalyze(book)}>
          <Sparkles data-icon="inline-start" aria-hidden="true" />
          {canSummarize ? "生成简介" : analyzedCount ? "继续提炼" : "提炼章节"}
        </Button>
      </div>
    {/if}

    {#if book.summary}
      <section class="border-b pb-7" aria-labelledby="book-summary-title">
        <h2 id="book-summary-title" class="mb-3 text-lg font-semibold">简介</h2>
        <p class="wrap-anywhere whitespace-pre-line text-base/7 sm:text-lg/8">{book.summary}</p>
      </section>
    {/if}
    <h2 class="text-lg font-semibold">全书要点</h2>
    <div class="flex flex-col gap-6">
      {#each pointGroups as group (group.number)}
        <section class="flex flex-col gap-3 border-b pb-5 last:border-b-0" aria-labelledby={`points-${group.number}`}>
          <h3 id={`points-${group.number}`}>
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
          </h3>
          {@render pointList(group.points, "gap-3 text-base/7 sm:text-lg/8")}
        </section>
      {:else}
        <p class="text-sm text-muted-foreground">
          {analyzedCount === book.chapters.length ? "这本书没有提炼出要点。" : "已提炼的要点会显示在这里。"}
        </p>
      {/each}
    </div>
  {/if}
</ReaderLayout>
