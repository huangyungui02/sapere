<script lang="ts">
  import { page } from "$app/state";
  import ThinkingRoute from "#lib/features/thinking/thinking-route.svelte";
</script>
<ThinkingRoute id={page.params.thoughtId ?? null} />
