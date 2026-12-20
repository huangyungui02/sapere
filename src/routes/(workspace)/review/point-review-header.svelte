<script lang="ts">
  import { ArrowLeft, ChevronLeft, ChevronRight } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { PointStatus } from "#lib/types.js";

  const STATUS_TABS: { value: PointStatus; label: string }[] = [
    { value: "pending", label: "待回顾" },
    { value: "curated", label: "已沉淀" },
    { value: "uncurated", label: "未沉淀" },
  ];

  let {
    activeTab,
    counts,
    currentIndex,
    totalCount,
    disabled,
    onBack,
    onSelectTab,
    onStep,
  }: {
    activeTab: PointStatus;
    counts: Record<PointStatus, number>;
    currentIndex: number;
    totalCount: number;
    disabled: boolean;
    onBack: () => void;
    onSelectTab: (status: PointStatus) => void;
    onStep: (delta: number) => void;
  } = $props();
</script>

<div class="flex shrink-0 flex-wrap items-center gap-3 border-b px-4 py-2.5 sm:px-6">
  <Button variant="ghost" size="sm" {disabled} onclick={onBack}>
    <ArrowLeft data-icon="inline-start" aria-hidden="true" /> 返回
  </Button>
  <div class="flex items-center gap-1" role="tablist" aria-label="卡片状态筛选">
    {#each STATUS_TABS as tab (tab.value)}
      <Button
        variant={activeTab === tab.value ? "secondary" : "ghost"}
        size="sm"
        role="tab"
        aria-selected={activeTab === tab.value}
        {disabled}
        onclick={() => onSelectTab(tab.value)}
      >
        <span>{tab.label}</span>
        <span class="ml-1 text-xs tabular-nums text-muted-foreground">
          {counts[tab.value]}
        </span>
      </Button>
    {/each}
  </div>

  {#if totalCount > 0}
    <div class="ml-auto flex items-center gap-1.5">
      <span class="mr-1 text-xs tabular-nums text-muted-foreground">
        {currentIndex + 1} / {totalCount}
      </span>
      <Button
        variant="outline"
        size="icon-sm"
        aria-label="上一张卡片"
        title="上一张（←）"
        disabled={totalCount <= 1 || disabled}
        onclick={() => onStep(-1)}
      >
        <ChevronLeft aria-hidden="true" />
      </Button>
      <Button
        variant="outline"
        size="icon-sm"
        aria-label="下一张卡片"
        title="下一张（→）"
        disabled={totalCount <= 1 || disabled}
        onclick={() => onStep(1)}
      >
        <ChevronRight aria-hidden="true" />
      </Button>
    </div>
  {/if}
</div>
