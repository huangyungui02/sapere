<script lang="ts">
  import { prefersReducedMotion } from "svelte/motion";
  import { fly, slide } from "svelte/transition";
  import { ChevronDown, ChevronUp } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import PointSourceLabel from "#lib/features/point-review/point-source-label.svelte";
  import type { PointItem } from "#lib/types.js";

  export type SimilarPointCard = {
    point: PointItem;
    similarity: number;
  };

  let {
    cards,
    expanded,
    onToggle,
  }: {
    cards: SimilarPointCard[];
    expanded: boolean;
    onToggle: (expanded: boolean) => void;
  } = $props();
</script>

<div role="group" aria-label="相似要点">
  {#if !expanded}
    <div
      id="similar-point-previews"
      class="flex flex-col"
      in:slide={{ duration: prefersReducedMotion.current ? 0 : 200 }}
    >
      {#each cards.slice(0, 3) as { point, similarity }, index (point.point_id)}
        <button
          type="button"
          class="group relative -mt-3 flex min-w-0 items-center gap-3 rounded-2xl border bg-card px-4 pt-5 pb-2.5 text-left text-card-foreground shadow-xs transition-colors hover:border-primary/40 hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring sm:px-5"
          style:z-index={3 - index}
          style:margin-inline={`${(index + 1) * 0.5}rem`}
          aria-expanded={false}
          aria-controls="expanded-similar-points"
          aria-label={`展开全部 ${cards.length} 条相似要点`}
          onclick={() => onToggle(true)}
        >
          <span class="min-w-0 flex-1 truncate text-sm font-normal">{point.content}</span>
          <span class="shrink-0 text-xs tabular-nums text-muted-foreground" title="余弦相似度">
            {similarity.toFixed(2)}
          </span>
          {#if index === 2 && cards.length > 3}
            <span class="shrink-0 text-xs text-muted-foreground">共 {cards.length} 条</span>
          {/if}
          <ChevronDown
            aria-hidden="true"
            class="size-4 shrink-0 text-muted-foreground group-hover:text-foreground"
          />
        </button>
      {/each}
    </div>
  {/if}

  <div id="expanded-similar-points">
    {#if expanded}
      <div
        class="flex flex-col gap-2.5 px-2 pt-4 pb-1 sm:px-3"
        transition:slide={{ duration: prefersReducedMotion.current ? 0 : 240 }}
      >
        <Button
          id="collapse-similar-points"
          variant="ghost"
          size="sm"
          class="w-full justify-between px-2 text-foreground/80"
          aria-label={`收起相似要点（${cards.length} 条）`}
          aria-expanded={true}
          aria-controls="expanded-similar-points"
          onclick={() => onToggle(false)}
        >
          <span class="flex items-baseline gap-2 font-medium">
            相似要点
            <span class="text-xs tabular-nums text-muted-foreground">{cards.length}</span>
          </span>
          <ChevronUp aria-hidden="true" class="text-muted-foreground" />
        </Button>
        {#each cards as { point, similarity }, index (point.point_id)}
          <article
            class="rounded-xl border border-border/80 bg-card px-4 py-3 text-card-foreground sm:px-5 sm:py-4"
            in:fly|global={{
              y: prefersReducedMotion.current ? 0 : -8,
              duration: prefersReducedMotion.current ? 0 : 200,
              delay: prefersReducedMotion.current ? 0 : Math.min(index, 5) * 45,
            }}
          >
            <p class="whitespace-pre-line text-base/relaxed font-normal wrap-anywhere">
              {point.content}
            </p>
            <footer
              class="mt-2 flex items-center justify-between gap-3 text-xs text-muted-foreground"
            >
              <PointSourceLabel {point} />
              <span class="shrink-0 tabular-nums" title="余弦相似度">
                {similarity.toFixed(2)}
              </span>
            </footer>
          </article>
        {/each}
      </div>
    {/if}
  </div>
</div>
