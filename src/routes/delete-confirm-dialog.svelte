<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import type { DeleteTarget, PointRetention } from "#lib/types.js";

  let {
    target = $bindable<DeleteTarget | null>(null),
    busy,
    deleting,
    onConfirm,
  }: {
    target: DeleteTarget | null;
    busy: boolean;
    deleting: boolean;
    onConfirm: (target: DeleteTarget, pointRetention: PointRetention) => void;
  } = $props();

  let retention = $state<PointRetention | null>(null);

  function confirm(value: PointRetention) {
    if (!target || busy) return;
    retention = value;
    onConfirm(target, value);
  }

  const sourceLabel = $derived(
    target?.kind === "book" ? "书籍" : target?.kind === "episode" ? "单集" : target?.kind === "youtube" ? "视频" : "播客节目",
  );
</script>

<Dialog.Root
  open={target !== null}
  onOpenChange={(open) => {
    if (!open && !deleting) target = null;
  }}
>
  <Dialog.Content class="sm:max-w-lg" showCloseButton={!deleting} escapeKeydownBehavior={deleting ? "ignore" : "close"} interactOutsideBehavior={deleting ? "ignore" : "close"}>
    <Dialog.Header>
      <Dialog.Title>删除{sourceLabel}</Dialog.Title>
      <Dialog.Description>
        {#if target?.kind === "book"}
          删除「{target.title}」及其所有章节和图片。
        {:else if target?.kind === "episode"}
          删除「{target.title}」及其转录。删除最后一期时，节目也会从资料库移除。
        {:else if target?.kind === "youtube"}
          从资料库删除「{target.title}」。
        {:else if target}
          删除「{target.title}」及已导入的单集和转录。
        {/if}
        要保留哪些知识卡片？
      </Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer class="grid grid-cols-2 sm:flex">
      <Button type="button" variant="outline" disabled={busy} onclick={() => (target = null)}>
        取消
      </Button>
      {#if target}
        <Button type="button" variant="outline" disabled={busy} onclick={() => confirm("keep_all")}>
          {#if deleting && retention === "keep_all"}<Spinner data-icon="inline-start" /> 正在删除{:else}保留所有{/if}
        </Button>
        <Button type="button" variant="outline" disabled={busy} onclick={() => confirm("keep_curated")}>
          {#if deleting && retention === "keep_curated"}<Spinner data-icon="inline-start" /> 正在删除{:else}保留已沉淀{/if}
        </Button>
        <Button type="button" variant="destructive" disabled={busy} onclick={() => confirm("delete_all")}>
          {#if deleting && retention === "delete_all"}<Spinner data-icon="inline-start" /> 正在删除{:else}全部删除{/if}
        </Button>
      {/if}
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
