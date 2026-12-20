<script lang="ts">
  import {
    BookOpen,
    FileText,
    GitMerge,
    Podcast,
    Video,
    SkipForward,
    Bookmark,
    Trash2,
  } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import type { PointItem, PointStatus } from "#lib/types.js";

  let {
    point,
    showSource = false,
    reviewActions,
    onToggleSource,
  }: {
    point: PointItem;
    showSource?: boolean;
    reviewActions?: {
      disabled: boolean;
      sending: boolean;
      pending: "curate" | "skip" | "delete" | null;
      onSetStatus: (status: PointStatus) => void;
      onDelete: () => void;
      onNext?: () => void;
      onMerge?: () => void;
    };
    onToggleSource?: () => void;
  } = $props();
</script>

<article class="overflow-hidden rounded-2xl border border-border/80 bg-card text-card-foreground shadow-xs">
  <header class="flex items-center justify-between gap-3 border-b border-border/60 bg-muted/20 px-6 py-2.5 sm:px-8">
    <div class="flex min-w-0 flex-1 items-center gap-2 text-sm text-muted-foreground">
      {#if point.source_kind === "book"}
        <BookOpen aria-hidden="true" class="size-3.5 shrink-0" />
      {:else if point.source_kind === "podcast"}
        <Podcast aria-hidden="true" class="size-3.5 shrink-0" />
      {:else if point.source_kind === "video"}
        <Video aria-hidden="true" class="size-3.5 shrink-0" />
      {:else}
        <GitMerge aria-hidden="true" class="size-3.5 shrink-0" />
      {/if}
      <p class="min-w-0 truncate font-medium text-foreground/75" title={point.source_title}>
        {point.source_title}
      </p>
    </div>
    {#if onToggleSource}
      <Button
        variant={showSource ? "secondary" : "ghost"}
        size="xs"
        class="text-sm text-muted-foreground hover:text-foreground"
        aria-expanded={showSource}
        onclick={onToggleSource}
      >
        <FileText data-icon="inline-start" aria-hidden="true" />
        {showSource ? "收起来源" : "查看来源"}
      </Button>
    {/if}
  </header>

  <div class="p-6 sm:p-8">
    <p class="whitespace-pre-line text-base/7 font-medium tracking-tight wrap-anywhere sm:text-lg/8">
      {point.content}
    </p>
  </div>

  {#if reviewActions}
    <div class="grid grid-cols-[minmax(0,1fr)_auto] items-end gap-2 border-t border-border/60 bg-muted/20 px-6 py-3 sm:px-8">
      <div class="flex flex-wrap items-center gap-2">
        <Button
          variant={point.status === "curated" ? "outline" : "default"}
          size="sm"
          disabled={reviewActions.disabled}
          onclick={() => reviewActions?.onSetStatus(point.status === "curated" ? "uncurated" : "curated")}
        >
          {#if reviewActions.pending === "curate"}
            <Spinner data-icon="inline-start" aria-label="正在更新沉淀状态" />
          {:else}
            <Bookmark data-icon="inline-start" fill={point.status === "curated" ? "currentColor" : "none"} aria-hidden="true" />
          {/if}
          {point.status === "curated" ? "取消沉淀" : "沉淀"}
        </Button>
        {#if reviewActions.onMerge}
          <Button
            data-point-merge
            variant="outline"
            size="sm"
            disabled={reviewActions.disabled || reviewActions.sending}
            onclick={reviewActions.onMerge}
          >
            <GitMerge data-icon="inline-start" aria-hidden="true" />
            合并
          </Button>
        {/if}
        <Button
          variant="ghost"
          size="sm"
          class="text-muted-foreground hover:text-destructive"
          disabled={reviewActions.disabled || reviewActions.sending}
          onclick={reviewActions.onDelete}
        >
          {#if reviewActions.pending === "delete"}<Spinner data-icon="inline-start" aria-label="正在删除" />{:else}<Trash2 data-icon="inline-start" aria-hidden="true" />{/if}
          删除
        </Button>
      </div>

      <Button
        variant="ghost"
        size="sm"
        class="text-muted-foreground hover:text-foreground"
        disabled={reviewActions.disabled || (point.status !== "pending" && !reviewActions.onNext)}
        onclick={() => point.status === "pending" ? reviewActions?.onSetStatus("uncurated") : reviewActions?.onNext?.()}
      >
        {#if reviewActions.pending === "skip"}<Spinner data-icon="inline-start" aria-label="正在跳过" />{:else}<SkipForward data-icon="inline-start" aria-hidden="true" />{/if}
        {point.status === "pending" ? "跳过" : "下一张"}
      </Button>
    </div>
  {/if}
</article>
