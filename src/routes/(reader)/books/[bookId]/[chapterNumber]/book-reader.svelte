<script lang="ts">
  import ReaderLayout from "../../../reader-layout.svelte";
  import { renderMarkdown } from "#lib/markdown/render-markdown.js";
  import type { BookPreview, GeminiModelInfo } from "#lib/types.js";
  import type { ReaderAnnotations } from "../../../reader-annotations.js";

  let {
    book,
    models,
    selected,
    annotations,
  }: {
    book: BookPreview;
    models: GeminiModelInfo[];
    selected: number;
    annotations: ReaderAnnotations;
  } = $props();

  let reader = $state<HTMLElement>();

  const chapter = $derived(book.chapters[selected]);
  const renderedHtml = $derived(
    chapter ? renderMarkdown(chapter.markdown, book.directory) : "",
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

</script>

<ReaderLayout
  title={chapter?.title ?? book.title}
  hideHeading={hideChapterHeading}
  source={chapter ? { kind: "chapter", book_id: book.book_id, number: chapter.number } : undefined}
  {models}
  {annotations}
  bind:scrollArea={reader}
>
  {#if chapter}
    <article class="typeset wrap-anywhere text-[0.9375rem] sm:text-base">
      <!-- eslint-disable-next-line svelte/no-at-html-tags -->
      {@html renderedHtml}
    </article>
  {/if}
</ReaderLayout>
