<script lang="ts">
  import { FileText, X } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { formatTimestamp } from "#lib/format-timestamp.js";
  import type { TranscriptSegment } from "#lib/types.js";

  let { id, segments, expanded, onCollapse, onSeek }: {
    id: string;
    segments: TranscriptSegment[];
    expanded: boolean;
    onCollapse: () => void;
    onSeek?: (seconds: number) => void;
  } = $props();

  const wordCount = $derived(segments.reduce((sum, segment) => sum + segment.text.length, 0));
</script>

<aside
  {id}
  aria-labelledby={`${id}-title`}
  class={[
    "min-w-0 flex-col border-t bg-muted/20 lg:min-h-0 lg:border-t-0 lg:border-l",
    expanded ? "flex" : "hidden",
  ]}
>
  <div class="flex h-14 shrink-0 items-center justify-between gap-2 border-b bg-background/80 px-5">
    <div class="flex items-center gap-2">
      <FileText size={16} aria-hidden="true" class="text-muted-foreground" />
      <h3 id={`${id}-title`} class="text-sm font-semibold">文字稿</h3>
      <span class="text-xs tabular-nums text-muted-foreground">
        约 {wordCount.toLocaleString("zh-CN")} 字
      </span>
    </div>
    <Button
      id={`${id}-collapse`}
      variant="ghost"
      size="icon-sm"
      aria-label="收起文字稿"
      title="收起文字稿"
      aria-controls={id}
      aria-expanded={expanded}
      onclick={onCollapse}
    >
      <X aria-hidden="true" />
    </Button>
  </div>

  <!-- svelte-ignore a11y_no_noninteractive_tabindex (The transcript pane must be keyboard-scrollable.) -->
  <div
    tabindex="0"
    class="min-h-0 flex-1 overflow-y-auto overscroll-contain outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
  >
    <ol class="mx-auto flex max-w-3xl flex-col gap-4 px-5 py-6 sm:px-8 sm:py-7">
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
</aside>
