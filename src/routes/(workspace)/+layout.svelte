<script lang="ts">
  import { goto, afterNavigate } from "$app/navigation";
  import { page } from "$app/state";
  import WorkspaceSidebar from "#lib/features/library/workspace-sidebar.svelte";
  import { getWorkspaceContext } from "#lib/features/library/workspace-context.js";
  import { setReviewLayout, type ReviewLayout } from "#lib/features/point-review/review-layout.js";

  let { children } = $props();
  const { workspace, thinking, openSettings } = getWorkspaceContext();
  let mobileOpen = $state(false);
  let mergeOpen = $state(false);
  const view = $derived(page.url.pathname.startsWith("/thinking") ? "thinking" : page.url.pathname === "/" ? "library" : "knowledge");
  setReviewLayout({ setMergeOpen: (open) => (mergeOpen = open) } satisfies ReviewLayout);
  afterNavigate(() => { mobileOpen = false; mergeOpen = false; });
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-hidden md:flex-row">
  <WorkspaceSidebar {view} {thinking} pendingCount={workspace.pendingPointCount} busy={workspace.busy} inert={mergeOpen}
    bind:mobileOpen onNavigate={(target) => void goto(target === "library" ? "/" : "/knowledge")}
    onNewThought={() => { thinking.newThought(); void goto("/thinking"); }}
    onSelectThought={(id) => void goto(`/thinking/${encodeURIComponent(id)}`)} onSettings={openSettings} />
  <div class={["min-h-0 min-w-0 flex-1 flex-col overflow-hidden md:flex", mobileOpen ? "hidden" : "flex"]}>
    {@render children()}
  </div>
</div>
