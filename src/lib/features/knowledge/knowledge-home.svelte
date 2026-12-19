<script lang="ts">
  import { ChevronRight, Layers, Search, Sparkles } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import * as InputGroup from "#lib/components/ui/input-group/index.js";
  import PointSourceLabel from "#lib/features/point-review/point-source-label.svelte";
  import type { PointItem, PointStatus, Topic } from "#lib/types.js";

  let { points, topics, busy, filter = $bindable("all"), query = $bindable(""), topicFilter = $bindable(""), classificationProgress, classificationResult, onClassify, onReview, onSelect }: {
    points: PointItem[];
    busy: boolean;
    topics: Topic[];
    topicFilter?: string;
    classificationProgress: string | null;
    classificationResult: string;
    onClassify: () => void;
    filter?: PointStatus | "all";
    query?: string;
    onReview: () => void;
    onSelect: (point: PointItem) => void;
  } = $props();

  const statusLabels: Record<PointStatus, string> = {
    inbox: "待回顾", useful: "有用", skipped: "跳过",
  };
  const filters = [
    { value: "all", label: "全部" },
    { value: "inbox", label: "待回顾" },
    { value: "useful", label: "有用" },
    { value: "skipped", label: "跳过" },
  ] as const;

  const available = $derived(points.filter((point) => !point.merged_into));
  const counts = $derived({
    all: available.length,
    inbox: available.filter((point) => point.status === "inbox").length,
    useful: available.filter((point) => point.status === "useful").length,
    skipped: available.filter((point) => point.status === "skipped").length,
  });
  const topicCounts = $derived.by(() => {
    const counts = new Map<string, number>();
    for (const point of available) {
      if (point.status !== "useful") continue;
      const key = point.topic_id ?? "other";
      counts.set(key, (counts.get(key) ?? 0) + 1);
    }
    return counts;
  });
  const topicNames = $derived(new Map(topics.map((topic) => [topic.topic_id, topic.name])));
  const selectedTopic = $derived(topicFilter === "other" || topicNames.has(topicFilter) ? topicFilter : "");
  const filtered = $derived.by(() => {
    const term = query.trim().toLocaleLowerCase();
    return available.filter((point) =>
      (filter === "all" || point.status === filter) &&
      (!selectedTopic || (point.status === "useful" && (point.topic_id ?? "other") === selectedTopic)) &&
      (!term || [point.content, point.source_title, point.source_subtitle, point.source_creator]
        .some((text) => text?.toLocaleLowerCase().includes(term))),
    );
  });
</script>

<div class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
  <div class="mx-auto flex w-full max-w-4xl flex-col px-5 py-7 sm:px-8 sm:py-9 lg:px-10">
    <header class="mb-6 flex flex-wrap items-center justify-between gap-4 border-b pb-5">
      <h1 class="text-2xl font-semibold tracking-tight">知识库</h1>
      <div class="flex flex-wrap items-center gap-2">
        <Button variant="outline" size="sm" disabled={busy || classificationProgress !== null} onclick={onClassify}>
          {#if classificationProgress}
            <Spinner data-icon="inline-start" />
          {:else}
            <Sparkles data-icon="inline-start" aria-hidden="true" />
          {/if}
          智能分类
        </Button>
        <Button variant="outline" size="sm" disabled={busy} onclick={onReview}>
          <Layers data-icon="inline-start" aria-hidden="true" />
          认知回顾
          {#if counts.inbox}
            <span class="text-xs tabular-nums text-muted-foreground">{counts.inbox}</span>
          {/if}
        </Button>
      </div>
    </header>

    <div class="mb-3 flex flex-wrap items-center justify-between gap-3">
      <div class="flex flex-wrap items-center gap-1" role="group" aria-label="认知要点状态">
        {#each filters as item (item.value)}
          <Button
            variant={filter === item.value ? "secondary" : "ghost"}
            size="sm"
            aria-pressed={filter === item.value}
            onclick={() => (filter = item.value)}
          >
            {item.label}<span class="text-xs tabular-nums text-muted-foreground">{counts[item.value]}</span>
          </Button>
        {/each}
      </div>
      <InputGroup.Root class="w-full sm:w-52">
        <InputGroup.Addon><Search aria-hidden="true" /></InputGroup.Addon>
        <InputGroup.Input bind:value={query} aria-label="搜索认知要点" placeholder="搜索认知要点" />
      </InputGroup.Root>
    </div>

    {#if classificationProgress || classificationResult}
      <p role="status" class="mb-3 text-sm text-muted-foreground">{classificationProgress ?? classificationResult}</p>
    {/if}

    <div class="mb-4 flex max-h-40 flex-wrap items-center gap-1 overflow-y-auto" role="group" aria-label="知识主题">
      <Button variant={!selectedTopic ? "secondary" : "ghost"} size="sm" aria-pressed={!selectedTopic} onclick={() => (topicFilter = "")}>全部要点</Button>
      {#each topics as topic (topic.topic_id)}
        <Button variant={selectedTopic === topic.topic_id ? "secondary" : "ghost"} size="sm" aria-pressed={selectedTopic === topic.topic_id} onclick={() => (topicFilter = topic.topic_id)}>
          {topic.name}<span class="text-xs tabular-nums text-muted-foreground">{topicCounts.get(topic.topic_id) ?? 0}</span>
        </Button>
      {/each}
      <Button variant={selectedTopic === "other" ? "secondary" : "ghost"} size="sm" aria-pressed={selectedTopic === "other"} onclick={() => (topicFilter = "other")}>
        其他<span class="text-xs tabular-nums text-muted-foreground">{topicCounts.get("other") ?? 0}</span>
      </Button>
    </div>

    {#if filtered.length}
      <ul class="divide-y divide-border border-y">
        {#each filtered as point (point.point_id)}
          <li>
            <button
              type="button"
              disabled={busy}
              class="group flex w-full items-center gap-4 rounded-lg px-2 py-4 text-left outline-none hover:bg-muted/50 focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-50 sm:px-3"
              onclick={() => onSelect(point)}
            >
              <div class="flex min-w-0 flex-1 flex-col gap-2">
                <p class="line-clamp-4 text-sm/6 wrap-anywhere">{point.content}</p>
                <div class="flex min-w-0 flex-wrap items-center gap-2">
                  <PointSourceLabel {point} />
                  <span class="text-xs text-muted-foreground">· {statusLabels[point.status]}</span>
                  {#if point.status === "useful"}
                    <span class="text-xs text-muted-foreground">· {topicNames.get(point.topic_id ?? "") ?? "其他"}</span>
                  {/if}
                </div>
              </div>
              <ChevronRight class="size-4 shrink-0 text-muted-foreground opacity-60 group-hover:opacity-100" aria-hidden="true" />
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <div class="flex flex-col items-center gap-3 py-24 text-center text-muted-foreground">
        <Layers class="size-7" aria-hidden="true" />
        <p class="text-sm">
          {available.length ? "没有符合条件的认知要点" : "从资料中提炼的认知要点将汇集在这里。"}
        </p>
      </div>
    {/if}
  </div>
</div>
