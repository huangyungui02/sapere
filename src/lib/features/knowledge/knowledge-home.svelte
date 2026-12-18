<script lang="ts">
  import { ChevronRight, Layers, Search } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as InputGroup from "#lib/components/ui/input-group/index.js";
  import PointSourceLabel from "#lib/features/point-review/point-source-label.svelte";
  import type { PointItem, PointStatus } from "#lib/types.js";

  let { points, busy, filter = $bindable("all"), query = $bindable(""), onReview, onSelect }: {
    points: PointItem[];
    busy: boolean;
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
  const filtered = $derived.by(() => {
    const term = query.trim().toLocaleLowerCase();
    return available.filter((point) =>
      (filter === "all" || point.status === filter) &&
      (!term || [point.content, point.source_title, point.source_subtitle, point.source_creator]
        .some((text) => text?.toLocaleLowerCase().includes(term))),
    );
  });
</script>

<div class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
  <div class="mx-auto flex w-full max-w-4xl flex-col px-5 py-7 sm:px-8 sm:py-9 lg:px-10">
    <header class="mb-6 flex flex-wrap items-center justify-between gap-4 border-b pb-5">
      <h1 class="text-2xl font-semibold tracking-tight">知识库</h1>
      <Button variant="outline" size="sm" disabled={busy} onclick={onReview}>
        <Layers data-icon="inline-start" aria-hidden="true" />
        认知回顾
        {#if counts.inbox}
          <span class="text-xs tabular-nums text-muted-foreground">{counts.inbox}</span>
        {/if}
      </Button>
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
