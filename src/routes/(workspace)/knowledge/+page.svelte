<script lang="ts">
  import { snapshot } from "$app/navigation";
  import KnowledgeHome from "#lib/features/knowledge/knowledge-home.svelte";
  import { getWorkspaceContext } from "#lib/features/library/workspace-context.js";
  import { openReview } from "#lib/features/point-review/review-navigation.js";
  const { workspace } = getWorkspaceContext();
  let selection = $state("all");
  let query = $state("");
  snapshot({ capture: () => ({ selection, query }), restore: (value) => { selection = value.selection; query = value.query; } });
</script>

<KnowledgeHome points={workspace.points} busy={workspace.busy} bind:selection bind:query topics={workspace.topics}
  classificationProgress={workspace.classificationProgress} classificationResult={workspace.classificationResult}
  onClassify={() => workspace.classifyPoints()} onReview={() => openReview()}
  onSelect={(point) => openReview({ pointId: point.point_id })} />
