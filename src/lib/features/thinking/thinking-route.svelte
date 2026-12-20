<script lang="ts">
  import { goto } from "$app/navigation";
  import { untrack } from "svelte";
  import ThinkingPage from "./thinking-page.svelte";
  import { getWorkspaceContext } from "#lib/features/library/workspace-context.js";
  import { openReview } from "#lib/features/point-review/review-navigation.js";
  let { id }: { id: string | null } = $props();
  const { workspace, thinking } = getWorkspaceContext();
  $effect.pre(() => { const selected = id; untrack(() => thinking.select(selected)); });
  $effect(() => {
    if (id && thinking.loaded && !thinking.sessions.some((thought) => thought.thought_id === id)) {
      void goto("/thinking", { replaceState: true });
    }
  });
  function openPoint(id: string) {
    let point = workspace.points.find((item) => item.point_id === id);
    const visited = new Set<string>();
    while (point?.merged_into && !visited.has(point.point_id)) {
      visited.add(point.point_id);
      const target = point.merged_into;
      point = workspace.points.find((item) => item.point_id === target);
    }
    if (!point || point.merged_into) { workspace.notice = "这条知识卡片已不在知识库中。"; return; }
    openReview({ pointId: point.point_id });
  }
</script>
<ThinkingPage {thinking} models={workspace.geminiModels} onPoint={openPoint} />
