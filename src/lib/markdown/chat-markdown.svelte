<script lang="ts">
  import { renderChatMarkdown } from "#lib/markdown/render-markdown.js";

  let { content, complete }: { content: string; complete: boolean } = $props();

  const uid = $props.id();
  const rendered = $derived(
    renderChatMarkdown(content, {
      complete,
      footnotePrefix: `fn-${uid}`,
    }),
  );
</script>

<div class="typeset min-w-0 px-1 text-[0.9375rem]/7 wrap-anywhere">
  <!-- eslint-disable-next-line svelte/no-at-html-tags -->
  {@html rendered}
</div>
