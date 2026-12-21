<script lang="ts">
  import { Layers } from "@lucide/svelte";
  import EmptyState from "#lib/components/empty-state.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { PointStatus } from "#lib/types.js";

  let {
    activeTab,
    hasPoints,
  }: {
    activeTab: PointStatus;
    hasPoints: boolean;
  } = $props();

  const title = $derived(activeTab === "pending"
    ? hasPoints ? "待回顾已清空" : "还没有知识卡片"
    : activeTab === "curated" ? "还没有已沉淀的卡片" : "没有未沉淀的卡片");
  const description = $derived(activeTab === "pending"
    ? hasPoints ? "你已经处理完所有待回顾的卡片，可以切到其他标签继续整理。" : "在资料中使用 AI 提取或手动添加知识卡片。"
    : activeTab === "curated" ? "沉淀后的卡片会参与知识分类和检索。" : "回顾时点击「跳过」的卡片会保存在这里。");
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-auto">
  {#if !hasPoints}
    <EmptyState icon={Layers} {title} {description} class="p-6">
      <Button variant="outline" size="sm" href="/">前往资料库</Button>
    </EmptyState>
  {:else}
    <EmptyState icon={Layers} {title} {description} class="p-6" />
  {/if}
</div>
