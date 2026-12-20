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
      {#if activeTab === "pending"}
        {hasPoints ? "待回顾已清空" : "还没有知识卡片"}
      {:else if activeTab === "curated"}
        还没有已沉淀的卡片
      {:else}
        没有未沉淀的卡片
      {/if}
    </h2>
    <p class="mt-1.5 text-sm text-muted-foreground">
      {#if activeTab === "pending"}
        {hasPoints
          ? "你已经处理完所有待回顾的卡片，可以切到其他标签继续整理。"
          : "在资料的知识卡片页中使用 AI 提取或手动添加，卡片会出现在这里。"}
      {:else if activeTab === "curated"}
        沉淀后的卡片会集中在这里，并参与知识分类和检索。
      {:else}
        回顾时点击「跳过」的卡片会保存在这里。
      {/if}
    </p>
  </div>
</div>
