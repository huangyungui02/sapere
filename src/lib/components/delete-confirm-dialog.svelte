<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import type { PointRetention } from "#lib/types.js";

  export type DeleteTarget = { kind: "book" | "podcast" | "episode" | "youtube"; id: string; title: string };

  let {
    target = $bindable<DeleteTarget | null>(null),
    busy,
    onConfirm,
  }: {
    target: DeleteTarget | null;
    busy: boolean;
    onConfirm: (target: DeleteTarget, pointRetention: PointRetention) => void;
  } = $props();

  const sourceLabel = $derived(
    target?.kind === "book" ? "书籍" : target?.kind === "episode" ? "单集" : target?.kind === "youtube" ? "视频" : "播客节目",
  );
</script>

<Dialog.Root
  open={target !== null}
  onOpenChange={(open) => {
    if (!open) target = null;
  }}
>
  <Dialog.Content class="sm:max-w-lg">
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
        {#if target?.kind !== "youtube"}要保留哪些已提取的认知要点？{/if}
      </Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer class="grid grid-cols-2 sm:flex">
      <Button type="button" variant="outline" disabled={busy} onclick={() => (target = null)}>
        取消
      </Button>
      {#if target?.kind === "youtube"}
        <Button type="button" variant="destructive" disabled={busy} onclick={() => target && onConfirm(target, "delete_all")}>
          删除视频
        </Button>
      {:else if target}
        <Button type="button" variant="outline" disabled={busy} onclick={() => target && onConfirm(target, "keep_all")}>
          保留所有
        </Button>
        <Button type="button" variant="outline" disabled={busy} onclick={() => target && onConfirm(target, "keep_useful")}>
          保留有用
        </Button>
        <Button type="button" variant="destructive" disabled={busy} onclick={() => target && onConfirm(target, "delete_all")}>
          全部删除
        </Button>
      {/if}
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
