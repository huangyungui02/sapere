<script lang="ts">
  import {
    BookOpen,
    FileText,
    Podcast,
    SkipForward,
    ThumbsUp,
    Trash2,
  } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { PointItem, PointStatus } from "#lib/types.js";

  let {
    point,
    showSource,
    showReviewActions,
    busy,
    updatingStatus,
    sending,
    onSetStatus,
    onDelete,
    onToggleSource,
  }: {
    point: PointItem;
    showSource: boolean;
    showReviewActions: boolean;
    busy: boolean;
    updatingStatus: boolean;
    sending: boolean;
    onSetStatus: (status: PointStatus) => void;
    onDelete: () => void;
    onToggleSource: () => void;
  } = $props();

  const actionsDisabled = $derived(updatingStatus || busy);
</script>

<article class="overflow-hidden rounded-2xl border border-border/80 bg-card text-card-foreground shadow-xs">
  <header class="flex items-center justify-between gap-3 border-b border-border/60 bg-muted/20 px-6 py-2.5 sm:px-8">
    <div class="flex min-w-0 flex-1 items-center gap-2 text-sm text-muted-foreground">
      {#if point.source_kind === "book"}
        <BookOpen aria-hidden="true" class="size-3.5 shrink-0" />
      {:else}
        <Podcast aria-hidden="true" class="size-3.5 shrink-0" />
      {/if}
      <p class="min-w-0 truncate font-medium text-foreground/75" title={point.source_title}>
        {point.source_title}
      </p>
    </div>
    <Button
      variant={showSource ? "secondary" : "ghost"}
      size="xs"
      class="text-sm text-muted-foreground hover:text-foreground"
      aria-expanded={showSource}
      onclick={onToggleSource}
    >
      <FileText data-icon="inline-start" aria-hidden="true" />
      {showSource ? "收起原文" : "查看原文"}
    </Button>
  </header>

  <div class="p-6 sm:p-8">
    <p class="whitespace-pre-line text-lg/8 font-medium tracking-tight wrap-anywhere sm:text-[1.25rem]/9">
      {point.content}
    </p>
  </div>

  {#if showReviewActions}
    <div class="grid grid-cols-[minmax(0,1fr)_auto] items-end gap-2 border-t border-border/60 bg-muted/20 px-6 py-3 sm:px-8">
      <div class="flex flex-wrap items-center gap-2">
        {#if point.status !== "useful"}
          <Button
            variant={point.status === "inbox" ? "default" : "outline"}
            size="sm"
            disabled={actionsDisabled}
            onclick={() => onSetStatus("useful")}
          >
            <ThumbsUp data-icon="inline-start" aria-hidden="true" />
            有用
          </Button>
        {/if}
        <Button
          variant="ghost"
          size="sm"
          class="text-muted-foreground hover:text-destructive"
          disabled={actionsDisabled || sending}
          onclick={onDelete}
        >
          <Trash2 data-icon="inline-start" aria-hidden="true" />
          移除
        </Button>
      </div>

      {#if point.status !== "skipped"}
        <Button
          variant="ghost"
          size="sm"
          class="text-muted-foreground hover:text-foreground"
          disabled={actionsDisabled}
          onclick={() => onSetStatus("skipped")}
        >
          <SkipForward data-icon="inline-start" aria-hidden="true" />
          跳过
        </Button>
      {/if}
    </div>
  {/if}
</article>
