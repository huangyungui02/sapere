<script lang="ts">
  import ReaderPage from "#lib/features/library/reader-page.svelte";
  import type { PageProps } from "./$types";
  let { data }: PageProps = $props();
</script>
{#key data.video.video_id}
  <ReaderPage reader={{ kind: "video", video: data.video }} />
{/key}
