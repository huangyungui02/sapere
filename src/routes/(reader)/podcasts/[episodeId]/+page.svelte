<script lang="ts">
  import ReaderPage from "#lib/features/library/reader-page.svelte";
  import type { PageProps } from "./$types";
  let { data }: PageProps = $props();
</script>
{#key data.episode.episode_id}
  <ReaderPage reader={{ kind: "podcast", episode: data.episode }} />
{/key}
