<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { ArrowLeft } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { getWorkspaceContext } from "#lib/features/library/workspace-context.js";
  import { getReviewLayout } from "#lib/features/point-review/review-layout.js";
  import PointReview from "#lib/features/point-review/point-review.svelte";
  import { reviewPointIds } from "#lib/features/point-review/review-navigation.js";
  import { onMount } from "svelte";
  const { workspace } = getWorkspaceContext();
  const { setMergeOpen } = getReviewLayout();
  let mergeOpen = $state(false);
  const scopedIds = $derived(reviewPointIds(workspace.points, page.url.searchParams));
  const initialPoint = $derived(workspace.points.find((point) => point.point_id === page.url.searchParams.get("point")) ?? null);
  function back() {
    if (page.state.reviewFrom) history.back();
    else void goto("/knowledge", { replaceState: true });
  }
  onMount(() => {
    if (!workspace.busy) void workspace.refreshPoints().catch((error) => (workspace.notice = String(error)));
    return () => setMergeOpen(false);
  });
</script>
<div class="flex shrink-0 items-center border-b px-3 py-2 sm:px-5" inert={mergeOpen}>
  <Button variant="ghost" size="sm" onclick={back}>
    <ArrowLeft data-icon="inline-start" aria-hidden="true" /> 返回
  </Button>
</div>
{#if !workspace.busy || workspace.points.length}
  {#key page.url.search}
    <PointReview points={workspace.points} {initialPoint} models={workspace.geminiModels} busy={workspace.busy}
      scope={(point) => scopedIds.has(point.point_id)}
      onPointUpdated={(point) => workspace.handlePointUpdated(point)}
      onPointsChanged={(changes) => workspace.handlePointsChanged(changes)}
      onError={(message) => (workspace.notice = message)}
      onMergeOpenChange={(open) => { mergeOpen = open; setMergeOpen(open); }} />
  {/key}
{/if}
