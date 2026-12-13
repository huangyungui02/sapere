<script lang="ts">
  import {
    BookmarkCheck,
    BookOpen,
    Check,
    FileText,
    Pencil,
    Podcast,
    RotateCcw,
    SkipForward,
    ThumbsUp,
    Trash2,
  } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import { Textarea } from "#lib/components/ui/textarea/index.js";
  import type { PointItem, PointStatus } from "#lib/types.js";

  let {
    point,
    showSource,
    busy,
    updatingStatus,
    sending,
    onSetStatus,
    onDelete,
    onToggleSource,
    onSaveContent,
  }: {
    point: PointItem;
    showSource: boolean;
    busy: boolean;
    updatingStatus: boolean;
    sending: boolean;
    onSetStatus: (status: PointStatus) => void;
    onDelete: () => void;
    onToggleSource: () => void;
    onSaveContent: (content: string) => Promise<boolean>;
  } = $props();

  let editingPointId = $state<string | null>(null);
  let editDraft = $state("");
  let savingContent = $state(false);

  const isEditing = $derived(editingPointId === point.point_id);
  const actionsDisabled = $derived(updatingStatus || savingContent || busy);

  function startEditing() {
    if (savingContent || busy) return;
    editingPointId = point.point_id;
    editDraft = point.content;
  }

  function cancelEditing() {
    if (savingContent) return;
    editingPointId = null;
    editDraft = "";
  }

  async function save() {
    const trimmed = editDraft.trim();
    if (!trimmed || savingContent || busy) return;
    if (trimmed === point.content) {
      editingPointId = null;
      return;
    }
    savingContent = true;
    try {
      const ok = await onSaveContent(trimmed);
      if (ok) editingPointId = null;
    } finally {
      savingContent = false;
    }
  }

  function handleEditKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      cancelEditing();
    } else if (event.key === "Enter" && (event.metaKey || event.ctrlKey) && !event.isComposing) {
      event.preventDefault();
      void save();
    }
  }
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
    {#if isEditing}
      <div class="flex flex-col gap-3">
        <Textarea
          bind:value={editDraft}
          rows={4}
          disabled={savingContent}
          placeholder="用自己的话记录这条认知要点…"
          class="text-base/7 sm:text-[1.0625rem]/8"
          onkeydown={handleEditKeydown}
        />
        <div class="flex items-center justify-end gap-1.5">
          <Button variant="ghost" size="sm" disabled={savingContent} onclick={cancelEditing}>
            取消
          </Button>
          <Button
            size="sm"
            disabled={!editDraft.trim() || savingContent}
            onclick={() => void save()}
          >
            {#if savingContent}
              <Spinner data-icon="inline-start" />
            {:else}
              <Check data-icon="inline-start" aria-hidden="true" />
            {/if}
            保存
          </Button>
        </div>
      </div>
    {:else}
      <p class="whitespace-pre-line text-lg/8 font-medium tracking-tight wrap-anywhere sm:text-[1.25rem]/9">
        {point.content}
      </p>
    {/if}
  </div>

  <div class="grid grid-cols-[minmax(0,1fr)_auto] items-end gap-2 border-t border-border/60 bg-muted/20 px-6 py-3 sm:px-8">
    <div class="flex flex-wrap items-center gap-2">
      {#if point.status === "inbox"}
        <Button size="sm" disabled={actionsDisabled} onclick={() => onSetStatus("useful")}>
          <ThumbsUp data-icon="inline-start" aria-hidden="true" />
          有用
        </Button>
        <Button
          variant="outline"
          size="sm"
          disabled={actionsDisabled}
          onclick={() => onSetStatus("settled")}
        >
          <BookmarkCheck data-icon="inline-start" aria-hidden="true" />
          沉淀
        </Button>
      {:else if point.status === "useful"}
        <Button size="sm" disabled={actionsDisabled} onclick={() => onSetStatus("settled")}>
          <BookmarkCheck data-icon="inline-start" aria-hidden="true" />
          沉淀
        </Button>
      {:else if point.status === "settled"}
        <Button
          variant="ghost"
          size="sm"
          disabled={actionsDisabled}
          onclick={() => onSetStatus("useful")}
        >
          <RotateCcw data-icon="inline-start" aria-hidden="true" />
          退回有用
        </Button>
      {:else}
        <Button
          variant="outline"
          size="sm"
          disabled={actionsDisabled}
          onclick={() => onSetStatus("useful")}
        >
          <ThumbsUp data-icon="inline-start" aria-hidden="true" />
          有用
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={actionsDisabled}
          onclick={() => onSetStatus("settled")}
        >
          <BookmarkCheck data-icon="inline-start" aria-hidden="true" />
          沉淀
        </Button>
      {/if}
      {#if !isEditing}
        <Button
          variant="ghost"
          size="sm"
          class="text-muted-foreground hover:text-foreground"
          aria-label="编辑要点"
          title="编辑要点"
          disabled={actionsDisabled}
          onclick={startEditing}
        >
          <Pencil data-icon="inline-start" aria-hidden="true" />
          <span class="hidden sm:inline">编辑</span>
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

    {#if point.status === "inbox" || point.status === "useful"}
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
</article>
