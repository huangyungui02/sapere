<script lang="ts">
  import { Streamdown } from "svelte-streamdown";
  import Math from "svelte-streamdown/math";

  let { content, complete }: { content: string; complete: boolean } = $props();
</script>

<Streamdown
  {content}
  static={complete}
  baseTheme="shadcn"
  components={{ math: Math }}
  katexConfig={{ output: "htmlAndMathml", throwOnError: false }}
  class="min-w-0 px-1 text-[0.9375rem]/7 wrap-anywhere"
  allowedLinkPrefixes={["https://", "http://", "mailto:"]}
  allowedImagePrefixes={[]}
  blockedLink="label"
/>
