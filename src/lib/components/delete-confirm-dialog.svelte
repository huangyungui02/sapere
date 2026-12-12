<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";

  export type DeleteTarget = { kind: "book" | "podcast"; id: string; title: string };

  let {
    target = $bindable<DeleteTarget | null>(null),
    busy,
    onConfirm,
  }: {
    target: DeleteTarget | null;
    busy: boolean;
    onConfirm: (target: DeleteTarget) => void;
  } = $props();
</script>

<Dialog.Root
  open={target !== null}
  onOpenChange={(open) => {
    if (!open) target = null;
  }}
>
  <Dialog.Content class="sm:max-w-sm">
    <Dialog.Header>
      <Dialog.Title>{target?.kind === "book" ? "删除书籍" : "删除播客"}</Dialog.Title>
      <Dialog.Description>
        {#if target?.kind === "book"}
          确定删除「{target.title}」及其所有章节和图片？此操作不可撤销。
        {:else if target}
          确定删除「{target.title}」及其转录文本？此操作不可撤销。
        {/if}
      </Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button type="button" variant="outline" disabled={busy} onclick={() => (target = null)}>
        取消
      </Button>
      <Button
        type="button"
        variant="destructive"
        disabled={busy || !target}
        onclick={() => target && onConfirm(target)}
      >
        确认删除
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
