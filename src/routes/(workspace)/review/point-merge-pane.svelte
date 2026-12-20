<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { onMount, tick } from "svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import { Textarea } from "#lib/components/ui/textarea/index.js";
  import type { PointChanges, PointItem } from "#lib/types.js";

  let {
    pointIds,
    pointsById,
    onMerged,
    onCancel,
  }: {
    pointIds: string[];
    pointsById: ReadonlyMap<string, PointItem>;
    onMerged: (changes: PointChanges, merged: PointItem) => void;
    onCancel: () => void;
  } = $props();

  let content = $state<string | null>(null);
  let progress = $state<"drafting" | "saving" | null>(null);
  let error = $state("");
  let titleEl = $state<HTMLHeadingElement>();

  onMount(() => {
    void generateMergeDraft();
    void tick().then(() => titleEl?.focus({ preventScroll: true }));
  });

  async function generateMergeDraft() {
    if (progress) return;
    progress = "drafting";
    error = "";
    try {
      content = await invoke<string>("draft_point_merge", { pointIds });
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      progress = null;
    }
  }

  async function saveMerge() {
    const trimmed = content?.trim();
    if (!trimmed || progress) return;
    progress = "saving";
    error = "";
    try {
      const merged = await invoke<PointItem>("save_point_merge", {
        pointIds,
        content: trimmed,
      });
      const sources = pointIds.flatMap((id) => {
        const point = pointsById.get(id);
        return point ? [{ ...point, merged_into: merged.point_id }] : [];
      });
      onMerged({ deleted_ids: [], updated: [merged, ...sources] }, merged);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      progress = null;
    }
  }

  function handleCancel() {
    if (progress) return;
    onCancel();
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    if (event.key === "Escape" && !progress) {
      event.preventDefault();
      handleCancel();
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<aside
  aria-labelledby="point-merge-title"
  class="flex min-h-0 min-w-0 flex-col border-t bg-muted/20 sm:border-t-0 sm:border-l"
>
  <header class="flex h-12 shrink-0 items-center border-b bg-background/80 px-4 sm:px-5">
    <h3
      bind:this={titleEl}
      id="point-merge-title"
      tabindex="-1"
      class="text-sm font-semibold focus:outline-none"
    >
      合并 {pointIds.length} 条卡片
    </h3>
  </header>

  <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto overscroll-contain p-4 xl:p-8">
    {#if content !== null}
      <Textarea
        aria-label="合并后的卡片正文"
        class="field-sizing-fixed min-h-28 flex-1 resize-none px-4 py-3 text-base/7 sm:text-lg/8 md:text-lg/8"
        bind:value={content}
        disabled={progress !== null}
      />
    {/if}
    {#if progress}
      <div role="status" class="flex shrink-0 items-center gap-2 text-sm text-muted-foreground">
        <Spinner />
        {progress === "drafting" ? "正在生成合并草稿…" : "正在生成向量并保存…"}
      </div>
    {/if}
    {#if error}
      <p role="alert" class="text-sm text-destructive">{error}</p>
    {/if}
  </div>

  <footer class="flex shrink-0 flex-wrap justify-end gap-2 border-t bg-background/80 px-4 py-3 sm:px-5">
    <Button variant="outline" disabled={progress !== null} onclick={handleCancel}>
      取消
    </Button>
    {#if content !== null}
      <Button disabled={progress !== null || !content.trim()} onclick={() => void saveMerge()}>
        保存
      </Button>
    {:else if !progress}
      <Button onclick={() => void generateMergeDraft()}>重新生成</Button>
    {/if}
  </footer>
</aside>
