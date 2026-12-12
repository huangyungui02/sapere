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
  <div class="p-6 sm:p-8">
    <div class="mb-4 flex items-start justify-between gap-3">
      <div class="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted-foreground">
        <span class="inline-flex items-center gap-1.5 font-medium text-foreground/75">
          {#if point.source_kind === "book"}
            <BookOpen size={13} aria-hidden="true" class="shrink-0 text-muted-foreground" />
          {:else}
            <Podcast size={13} aria-hidden="true" class="shrink-0 text-muted-foreground" />
          {/if}
          <span class="wrap-anywhere">{point.source_title}</span>
        </span>
        {#if point.source_subtitle}
          <span aria-hidden="true" class="text-muted-foreground/50">·</span>
          <span class="wrap-anywhere">{point.source_subtitle}</span>
        {/if}
        {#if point.source_creator}
          <span aria-hidden="true" class="text-muted-foreground/50">·</span>
          <span class="wrap-anywhere">{point.source_creator}</span>
        {/if}
      </div>

      {#if !isEditing}
        <Button
          variant="ghost"
          size="icon-xs"
          class="-mt-0.5 -mr-1 shrink-0 text-muted-foreground hover:text-foreground"
          aria-label="编辑要点"
          title="编辑要点"
          disabled={busy || updatingStatus}
          onclick={startEditing}
        >
          <Pencil aria-hidden="true" />
        </Button>
      {/if}
    </div>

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

  <div class="flex flex-wrap items-center justify-between gap-2 border-t border-border/60 bg-muted/20 px-6 py-3 sm:px-8">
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
        <Button
          variant="ghost"
          size="sm"
          disabled={actionsDisabled}
          onclick={() => onSetStatus("skipped")}
        >
          <SkipForward data-icon="inline-start" aria-hidden="true" />
          跳过
        </Button>
      {:else if point.status === "useful"}
        <Button size="sm" disabled={actionsDisabled} onclick={() => onSetStatus("settled")}>
          <BookmarkCheck data-icon="inline-start" aria-hidden="true" />
          沉淀
        </Button>
        <Button
          variant="ghost"
          size="sm"
          disabled={actionsDisabled}
          onclick={() => onSetStatus("skipped")}
        >
          <SkipForward data-icon="inline-start" aria-hidden="true" />
          跳过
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

    <Button
      variant={showSource ? "secondary" : "ghost"}
      size="sm"
      class="text-muted-foreground hover:text-foreground"
      onclick={onToggleSource}
    >
      <FileText data-icon="inline-start" aria-hidden="true" />
      {showSource ? "收起原文" : "查看原文"}
    </Button>
  </div>
</article>
