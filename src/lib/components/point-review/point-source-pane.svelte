<script lang="ts">
  import { X } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import { renderMarkdown } from "#lib/markdown.js";
  import type { PointSource } from "#lib/types.js";

  let {
    source,
    loading,
    onClose,
  }: {
    source: PointSource | null;
    loading: boolean;
    onClose: () => void;
  } = $props();

  const renderedHtml = $derived(
    source?.kind === "book_chapter" ? renderMarkdown(source.markdown, source.directory) : "",
  );

  function formatTimestamp(secs: number): string {
    const total = Math.max(0, Math.floor(secs));
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const seconds = total % 60;
    const mm = String(minutes).padStart(2, "0");
    const ss = String(seconds).padStart(2, "0");
    return hours > 0 ? `${hours}:${mm}:${ss}` : `${mm}:${ss}`;
  }
</script>

<aside
  aria-labelledby="point-source-title"
  class="flex min-h-0 min-w-0 flex-col border-t bg-muted/20 lg:border-t-0 lg:border-l"
>
  <div class="flex h-12 shrink-0 items-center justify-between gap-3 border-b bg-background/80 px-4 sm:px-5">
    <div class="min-w-0 flex-1">
      <h3 id="point-source-title" class="truncate text-sm font-semibold">
        {#if source?.kind === "book_chapter"}
          {source.chapter_title}
        {:else if source?.kind === "podcast"}
          {source.title}
        {:else}
          原文
        {/if}
      </h3>
    </div>
    <Button variant="ghost" size="icon-sm" aria-label="关闭原文" onclick={onClose}>
      <X aria-hidden="true" />
    </Button>
  </div>

  <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
  <div
    tabindex="0"
    class="min-h-0 flex-1 overflow-y-auto overscroll-contain outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
  >
    {#if loading && !source}
      <div class="grid h-full place-items-center p-8">
        <div class="flex items-center gap-2 text-sm text-muted-foreground">
          <Spinner class="size-4" />
          <span>正在加载原文…</span>
        </div>
      </div>
    {:else if source?.kind === "book_chapter"}
      <div class="mx-auto max-w-3xl px-5 py-6 sm:px-8 sm:py-8">
        <article class="typeset wrap-anywhere text-[0.9375rem] sm:text-base">
          <!-- eslint-disable-next-line svelte/no-at-html-tags -->
          {@html renderedHtml}
        </article>
      </div>
    {:else if source?.kind === "podcast"}
      {#if source.transcript.length}
        <ol class="mx-auto flex max-w-3xl flex-col gap-4 px-5 py-6 sm:px-8 sm:py-7">
          {#each source.transcript as segment, index (`${index}:${segment.start_secs}`)}
            <li class="flex items-baseline gap-3 sm:gap-4">
              <span class="shrink-0 px-1.5 py-0.5 font-mono text-xs tabular-nums text-muted-foreground">
                {formatTimestamp(segment.start_secs)}
              </span>
              <p class="min-w-0 flex-1 text-[0.9375rem]/7 wrap-anywhere sm:text-base/7">
                {segment.text}
              </p>
            </li>
          {/each}
        </ol>
      {:else}
        <p class="p-6 text-sm text-muted-foreground">这期播客没有可用的转录文本。</p>
      {/if}
    {:else if source?.kind === "deleted"}
      <p class="p-6 text-sm text-muted-foreground">原文已被删除。</p>
    {:else}
      <p class="p-6 text-sm text-muted-foreground">未能加载原文。</p>
    {/if}
  </div>
</aside>
