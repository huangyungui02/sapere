<script lang="ts">
  import { ChevronRight, Search } from "@lucide/svelte";
  import EmptyState from "#lib/components/empty-state.svelte";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import type { ThoughtSearch } from "#lib/types.js";
  import type { SvelteSet } from "svelte/reactivity";

  let { searches, thoughtId, expanded, onPoint }: {
    searches: ThoughtSearch[];
    thoughtId: string;
    expanded: SvelteSet<string>;
    onPoint: (id: string) => void;
  } = $props();
</script>

{#each searches as search (search.id)}
  {@const key = `${thoughtId}:${search.id}`}
  <details
    class="group rounded-lg border bg-card/50 text-sm"
    open={expanded.has(key)}
    ontoggle={(event) => {
      if (event.currentTarget.open) expanded.add(key);
      else expanded.delete(key);
    }}
  >
    <summary class="flex cursor-pointer list-none items-center gap-2 rounded-lg px-3 py-2 text-muted-foreground hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring [&::-webkit-details-marker]:hidden">
      {#if search.result === null}
        <Spinner class="size-4 shrink-0" />
      {:else}
        <Search class="size-4 shrink-0" aria-hidden="true" />
      {/if}
      <span class="shrink-0">{search.result === null ? "正在查询知识库" : "查询知识库"}</span>
      {#if search.query}
        <span class="min-w-0 flex-1 truncate" title={search.query}>{search.query}</span>
      {:else}
        <span class="flex-1"></span>
      {/if}
      {#if search.result?.kind === "matches"}
        <span class="shrink-0 text-xs tabular-nums">{search.result.points.length} 条卡片</span>
      {:else if search.result?.kind === "error"}
        <span class="shrink-0 text-xs text-destructive">查询失败</span>
      {/if}
      <ChevronRight class="size-4 shrink-0 transition-transform group-open:rotate-90" aria-hidden="true" />
    </summary>

    <div class="flex flex-col gap-2 border-t px-3 py-3">
      {#if search.result?.kind === "matches"}
        {#if search.result.points.length === 0}
          <EmptyState title="未找到相关知识卡片" class="p-3" />
        {:else}
          <ul class="flex flex-col divide-y divide-border">
            {#each search.result.points as point (point.point_id)}
              <li>
                <button type="button" class="block w-full rounded-md px-1 py-2 text-left hover:bg-muted/50 focus-visible:outline-2 focus-visible:outline-ring" onclick={() => onPoint(point.point_id)}>
                  <span class="line-clamp-2 leading-relaxed wrap-anywhere whitespace-pre-wrap">{point.content}</span>
                </button>
              </li>
            {/each}
          </ul>
        {/if}
      {:else if search.result?.kind === "error"}
        <p class="wrap-anywhere text-destructive">{search.result.message}</p>
      {:else if search.result?.kind === "text"}
        <p class="wrap-anywhere whitespace-pre-wrap">{search.result.text}</p>
      {:else}
        <p class="text-muted-foreground">正在查找可能相关的观点</p>
      {/if}
    </div>
  </details>
{/each}
