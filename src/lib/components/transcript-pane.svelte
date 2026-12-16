<script lang="ts">
  import { formatTimestamp } from "#lib/format-timestamp.js";
  import type { TranscriptSegment } from "#lib/types.js";

  let { segments, onSeek }: {
    segments: TranscriptSegment[];
    onSeek?: (seconds: number) => void;
  } = $props();

  const wordCount = $derived(segments.reduce((sum, segment) => sum + segment.text.length, 0));
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex (The transcript pane must be keyboard-scrollable.) -->
<div
  tabindex="0"
  class="min-h-0 flex-1 overflow-y-auto overscroll-contain outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
>
  <p class="mx-auto max-w-3xl px-5 pt-4 text-xs tabular-nums text-muted-foreground sm:px-8">约 {wordCount.toLocaleString("zh-CN")} 字</p>
  <ol aria-label="文字稿段落" class="mx-auto flex max-w-3xl flex-col gap-4 px-5 py-6 sm:px-8 sm:py-7">
    {#each segments as segment, index (`${index}:${segment.start_secs}`)}
      <li class="flex items-baseline gap-3 sm:gap-4">
        {#if onSeek}
          <button
            type="button"
            class="shrink-0 rounded px-1.5 py-0.5 font-mono text-xs tabular-nums text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring"
            title={`跳转到 ${formatTimestamp(segment.start_secs)}`}
            onclick={() => onSeek?.(segment.start_secs)}
          >
            {formatTimestamp(segment.start_secs)}
          </button>
        {:else}
          <span class="shrink-0 px-1.5 py-0.5 font-mono text-xs tabular-nums text-muted-foreground">
            {formatTimestamp(segment.start_secs)}
          </span>
        {/if}
        <p class="min-w-0 flex-1 text-[0.9375rem]/7 wrap-anywhere whitespace-pre-wrap sm:text-base/7">
          {segment.text}
        </p>
      </li>
    {/each}
  </ol>
</div>
