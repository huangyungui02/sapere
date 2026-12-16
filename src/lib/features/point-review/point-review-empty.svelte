<script lang="ts">
  import { Layers } from "@lucide/svelte";
  import type { PointStatus } from "#lib/types.js";

  let {
    activeTab,
    hasPoints,
  }: {
    activeTab: PointStatus;
    hasPoints: boolean;
  } = $props();
</script>

<div class="grid min-h-0 flex-1 place-items-center overflow-auto p-6 text-center">
  <div class="max-w-xs">
    <span
      class="mx-auto mb-4 grid size-12 place-items-center rounded-xl border bg-muted/50 text-muted-foreground"
    >
      <Layers size={22} aria-hidden="true" />
    </span>
    <h2 class="text-lg font-semibold">
      {#if activeTab === "inbox"}
        {hasPoints ? "待回顾已清空" : "还没有认知要点"}
      {:else if activeTab === "useful"}
        还没有标记为有用的要点
      {:else}
        没有跳过的要点
      {/if}
    </h2>
    <p class="mt-1.5 text-sm text-muted-foreground">
      {#if activeTab === "inbox"}
        {hasPoints
          ? "你已经处理完所有新提取的要点，可以切到其他标签继续整理。"
          : "在书籍中提炼章节，或在播客中提取要点后，卡片会自动出现在这里。"}
      {:else if activeTab === "useful"}
        把有启发、值得继续消化或讨论的要点标记为「有用」，会集中放在这里。
      {:else}
        已知或暂时用不上的要点会归档在这里。
      {/if}
    </p>
  </div>
</div>
