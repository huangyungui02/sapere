<script lang="ts">
  import { BookOpen, GitMerge, Podcast, Video } from "@lucide/svelte";
  import type { PointItem } from "#lib/types.js";

  let { point }: { point: Pick<PointItem, "source_kind" | "source_title"> } = $props();

  const icons = { book: BookOpen, podcast: Podcast, video: Video, merged: GitMerge };
  const Icon = $derived(icons[point.source_kind]);
</script>

<span class="flex min-w-0 items-center gap-1.5 text-xs text-muted-foreground">
  <Icon class="size-3.5 shrink-0" aria-hidden="true" />
  <span class="truncate" title={point.source_title}>{point.source_title}</span>
</span>
