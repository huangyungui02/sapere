<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import type { MergedPointDeletion, PointChanges, PointItem } from "#lib/types.js";

  let {
    target = $bindable<PointItem | null>(null),
    onDeleted,
  }: {
    target: PointItem | null;
    onDeleted: (changes: PointChanges) => void;
  } = $props();

  let deleting = $state(false);
  let error = $state("");

  async function confirm(deletion: MergedPointDeletion) {
    const current = target;
    if (!current || deleting) return;
    deleting = true;
    error = "";
    try {
      const changes = await invoke<PointChanges>("delete_merged_point", {
        pointId: current.point_id,
        deletion,
      });
      target = null;
      onDeleted(changes);
    } catch (err) {
      error = err instanceof Error ? err.message : String(err);
    } finally {
      deleting = false;
    }
  }

  function close() {
    if (deleting) return;
    error = "";
    target = null;
  }
</script>

<Dialog.Root
  open={target !== null}
  onOpenChange={(open) => {
    if (!open) close();
  }}
>
  <Dialog.Content
    class="sm:max-w-lg"
    showCloseButton={false}
    escapeKeydownBehavior={deleting ? "ignore" : "close"}
    interactOutsideBehavior="ignore"
  >
    <Dialog.Header>
      <Dialog.Title>删除合并卡片</Dialog.Title>
      <Dialog.Description>
        恢复卡片会把本次合并前的卡片放回「已沉淀」。一起删除会同时移除所有层级的参与卡片。
      </Dialog.Description>
    </Dialog.Header>
    {#if error}
      <p role="alert" class="text-sm text-destructive">{error}</p>
    {/if}
    <Dialog.Footer>
      <Button variant="outline" disabled={deleting} onclick={close}>取消</Button>
      <Button variant="outline" disabled={deleting} onclick={() => void confirm("restore")}>
        删除并恢复卡片
      </Button>
      <Button variant="destructive" disabled={deleting} onclick={() => void confirm("delete_all")}>
        一起删除
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
