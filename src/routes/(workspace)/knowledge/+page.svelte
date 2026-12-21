<script lang="ts">
  import { getWorkspaceContext } from "#lib/workspace/workspace-context.js";
  import { openReview } from "#lib/review-navigation.js";
  import { snapshot } from "$app/navigation";
  import { tick } from "svelte";
  import { Archive, BookmarkCheck, ChevronRight, Folder, Inbox, Layers, Search, Sparkles, X } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import EmptyState from "#lib/components/empty-state.svelte";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import * as InputGroup from "#lib/components/ui/input-group/index.js";
  import * as Select from "#lib/components/ui/select/index.js";
  import PointSourceLabel from "../point-source-label.svelte";
  import type { PointStatus } from "#lib/types.js";

  const { workspace } = getWorkspaceContext();
  const points = $derived(workspace.points);
  const topics = $derived(workspace.topics);
  const busy = $derived(workspace.busy);
  const classificationProgress = $derived(workspace.classificationProgress);
  const classificationResult = $derived(workspace.classificationResult);
  let selection = $state("all");
  let query = $state("");

  const statusLabels: Record<PointStatus, string> = {
    pending: "待回顾", curated: "已沉淀", uncurated: "未沉淀",
  };
  const filters = [
    { id: "all", label: "全部卡片", icon: Layers },
    { id: "pending", label: "待回顾", icon: Inbox },
    { id: "uncurated", label: "未沉淀", icon: Archive },
    { id: "curated", label: "已沉淀", icon: BookmarkCheck },
  ] as const;

  let listViewport: HTMLDivElement;
  snapshot({
    id: "knowledge-view",
    capture: () => ({ selection, query, scroll: listViewport?.scrollTop ?? 0 }),
    restore: (value) => {
      selection = value.selection;
      query = value.query;
      void tick().then(() => listViewport?.scrollTo(0, value.scroll));
    },
  });
  const available = $derived(points.filter((point) => !point.merged_into));
  const counts = $derived({
    all: available.length,
    pending: available.filter((point) => point.status === "pending").length,
    curated: available.filter((point) => point.status === "curated").length,
    uncurated: available.filter((point) => point.status === "uncurated").length,
  });
  const topicCounts = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const point of available) {
      if (point.status !== "curated") continue;
      const key = point.topic_id ?? "other";
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
    return counts;
  });
  const topicNames = $derived(new Map(topics.map((topic) => [topic.topic_id, topic.name])));
  const statusItems = $derived(filters.map((item) => ({ ...item, count: counts[item.id] })));
  const topicItems = $derived([
    ...topics.map((topic) => ({
      id: `topic:${topic.topic_id}`, label: topic.name, icon: Folder, count: topicCounts.get(topic.topic_id) ?? 0,
    })),
    { id: "topic:other", label: "其他", icon: Folder, count: topicCounts.get("other") ?? 0 },
  ]);
  const sections = $derived([
    { label: "浏览", items: statusItems, scrollable: false },
    { label: "知识主题", items: topicItems, scrollable: true },
  ]);
  const selected = $derived([...statusItems, ...topicItems].find((item) => item.id === selection) ?? statusItems[0]);
  const selectedTopic = $derived(selected.id.startsWith("topic:") ? selected.id.slice(6) : "");
  const canSearch = $derived(selected.id === "all" || selected.id === "curated" || Boolean(selectedTopic));
  const term = $derived(canSearch ? query.trim().toLocaleLowerCase() : "");
  const filtered = $derived.by(() => {
    return available.filter((point) =>
      (selectedTopic
        ? point.status === "curated" && (point.topic_id ?? "other") === selectedTopic
        : selected.id === "all" || point.status === selected.id) &&
      (!term || (point.status === "curated" && [point.content, point.source_title, point.source_subtitle, point.source_creator]
        .some((text) => text?.toLocaleLowerCase().includes(term)))),
    );
  });

  function selectNavigation(id: string) {
    selection = id;
    if (id === "pending" || id === "uncurated") query = "";
    listViewport?.scrollTo({ top: 0 });
  }

  function clearSearch() {
    query = "";
    listViewport?.scrollTo({ top: 0 });
  }
</script>

<div class="flex min-h-0 min-w-0 flex-1 overflow-hidden">
  <aside aria-label="知识库导航" class="hidden w-60 shrink-0 flex-col border-r bg-muted/25 lg:flex xl:w-64">
    <div class="flex h-17 shrink-0 items-center px-5">
      <h2 class="text-base font-semibold tracking-tight">知识库</h2>
    </div>
    <nav aria-label="知识分类" class="flex min-h-0 flex-1 flex-col px-3 pb-3">
      {#each sections as section (section.label)}
        <div class={["flex flex-col", section.scrollable ? "mt-5 min-h-0 flex-1" : "shrink-0"]}>
          <h3 class="shrink-0 px-2.5 pb-1 text-xs font-medium text-muted-foreground">{section.label}</h3>
          <div class={["flex flex-col gap-0.5", section.scrollable && "min-h-0 overflow-y-auto overscroll-contain"]}>
            {#each section.items as item (item.id)}
              <Button
                variant={selected.id === item.id ? "secondary" : "ghost"}
                class={["h-auto min-h-8 w-full justify-start gap-2 px-2.5 py-1.5 text-left whitespace-normal", selected.id !== item.id && "font-normal"]}
                aria-current={selected.id === item.id ? "true" : undefined}
                title={item.label}
                onclick={() => selectNavigation(item.id)}
              >
                <item.icon class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
                <span class="min-w-0 flex-1 wrap-anywhere leading-5">{item.label}</span>
                <span class="shrink-0 text-xs tabular-nums text-muted-foreground">{item.count}</span>
              </Button>
            {/each}
          </div>
        </div>
      {/each}
    </nav>
  </aside>

  <div class="flex min-h-0 min-w-0 flex-1 flex-col">
    <header class="shrink-0 border-b bg-background">
      <div class="mx-auto flex w-full max-w-4xl flex-col gap-4 px-5 pt-6 pb-4 sm:px-8 sm:pt-7 lg:px-6 xl:px-10">
        <div class="flex flex-wrap items-start justify-between gap-3">
          <div class="min-w-0">
            <h1 class="hidden text-2xl font-semibold tracking-tight wrap-anywhere lg:block">{selected.label}</h1>
            <h1 class="lg:hidden">
              <Select.Root type="single" value={selected.id} onValueChange={selectNavigation}>
                <Select.Trigger class="h-auto max-w-full gap-2 border-0 bg-transparent p-0 text-xl font-semibold tracking-tight shadow-none hover:bg-transparent data-[size=default]:h-auto dark:bg-transparent" aria-label="选择知识分类">
                  <span class="min-w-0 whitespace-normal text-left wrap-anywhere">{selected.label}</span>
                </Select.Trigger>
                <Select.Content align="start" class="w-72 max-w-[calc(100vw-2.5rem)]">
                  {#each sections as section (section.label)}
                    <Select.Group>
                      <Select.GroupHeading>{section.label}</Select.GroupHeading>
                      {#each section.items as item (item.id)}
                        <Select.Item value={item.id} label={item.label}>
                          <span class="min-w-0 flex-1 truncate" title={item.label}>{item.label}</span>
                          <span class="ml-2 shrink-0 text-xs tabular-nums text-muted-foreground">{item.count}</span>
                        </Select.Item>
                      {/each}
                    </Select.Group>
                  {/each}
                </Select.Content>
              </Select.Root>
            </h1>
            <p class="mt-1 text-xs tabular-nums text-muted-foreground">{filtered.length} 条知识卡片</p>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <Button variant="outline" size="sm" disabled={busy || classificationProgress !== null} onclick={() => workspace.classifyPoints()}>
              {#if classificationProgress}
                <Spinner data-icon="inline-start" />
              {:else}
                <Sparkles data-icon="inline-start" aria-hidden="true" />
              {/if}
              智能分类
            </Button>
            <Button variant="outline" size="sm" disabled={busy} onclick={() => openReview()}>
              <Layers data-icon="inline-start" aria-hidden="true" />
              认知回顾
              {#if counts.pending}
                <span class="text-xs tabular-nums text-muted-foreground">{counts.pending}</span>
              {/if}
            </Button>
          </div>
        </div>

        {#if canSearch || classificationProgress || classificationResult}
          <div class="flex flex-wrap items-center gap-x-3 gap-y-2">
            {#if canSearch}
              <InputGroup.Root class="w-full sm:max-w-80">
                <InputGroup.Addon><Search aria-hidden="true" /></InputGroup.Addon>
                <InputGroup.Input bind:value={query} aria-label="搜索已沉淀卡片" placeholder="搜索已沉淀卡片" oninput={() => listViewport?.scrollTo({ top: 0 })} />
                {#if query}
                  <InputGroup.Addon align="inline-end">
                    <InputGroup.Button size="icon-xs" aria-label="清除搜索" onclick={clearSearch}><X aria-hidden="true" /></InputGroup.Button>
                  </InputGroup.Addon>
                {/if}
              </InputGroup.Root>
            {/if}
            {#if classificationProgress || classificationResult}
              <p role="status" class="text-xs text-muted-foreground">{classificationProgress ?? classificationResult}</p>
            {/if}
          </div>
        {/if}
      </div>
    </header>

    <div bind:this={listViewport} class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
      <div class="mx-auto flex min-h-full w-full max-w-4xl flex-col px-5 pb-8 sm:px-8 lg:px-6 xl:px-10">
        {#if filtered.length}
          <ul class="divide-y divide-border">
            {#each filtered as point (point.point_id)}
              <li>
                <button
                  type="button"
                  disabled={busy}
                  class="group flex w-full items-center gap-3 rounded-lg px-2 py-5 text-left outline-none hover:bg-muted/50 focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50"
                  onclick={() => openReview({ pointId: point.point_id })}
                >
                  <div class="flex min-w-0 flex-1 flex-col gap-2.5">
                    <p class="line-clamp-4 text-sm/6 wrap-anywhere">{point.content}</p>
                    <div class="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1.5 text-xs text-muted-foreground">
                      <div class="min-w-0 flex-[1_1_12rem]"><PointSourceLabel {point} /></div>
                      {#if selected.id === "all"}
                        <span class="shrink-0">{statusLabels[point.status]}</span>
                      {/if}
                      {#if point.status === "curated" && !selectedTopic}
                        {@const topicName = topicNames.get(point.topic_id ?? "") ?? "其他"}
                        <span class="max-w-full truncate" title={topicName}>{topicName}</span>
                      {/if}
                    </div>
                  </div>
                  <ChevronRight class="size-4 shrink-0 text-muted-foreground opacity-60 group-hover:opacity-100" aria-hidden="true" />
                </button>
              </li>
            {/each}
          </ul>
        {:else if workspace.pending?.kind === "load-library"}
          <div role="status" class="flex flex-1 items-center justify-center gap-2 text-sm text-muted-foreground"><Spinner /> 正在加载知识库</div>
        {:else if term}
          <EmptyState icon={Search} title="没有符合搜索条件的知识卡片" description="试试其他关键词，或清除搜索。" class="p-6">
            <Button variant="outline" size="sm" onclick={clearSearch}>清除搜索</Button>
          </EmptyState>
        {:else if available.length}
          <EmptyState icon={selected.icon} title="此处暂无知识卡片" class="p-6">
            <Button variant="outline" size="sm" onclick={() => selectNavigation("all")}>查看全部卡片</Button>
          </EmptyState>
        {:else}
          <EmptyState icon={Layers} title="还没有知识卡片" description="从资料中提取或手动添加的知识卡片将汇集在这里。" class="p-6">
            <Button variant="outline" size="sm" disabled={busy} href="/">前往资料库</Button>
          </EmptyState>
        {/if}
      </div>
    </div>
  </div>
</div>
