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
        {hasPoints ? "待回顾已清空" : "还没有知识卡片"}
      {:else if activeTab === "useful"}
        还没有标记为有用的卡片
      {:else}
        没有跳过的卡片
      {/if}
    </h2>
    <p class="mt-1.5 text-sm text-muted-foreground">
      {#if activeTab === "inbox"}
        {hasPoints
          ? "你已经处理完所有待回顾的卡片，可以切到其他标签继续整理。"
          : "在资料的知识卡片页中使用 AI 提取或手动添加，卡片会出现在这里。"}
      {:else if activeTab === "useful"}
        把有启发、值得继续消化或讨论的卡片标记为「有用」，会集中放在这里。
      {:else}
        已知或暂时用不上的卡片会归档在这里。
      {/if}
    </p>
  </div>
</div>
