<script lang="ts">
  import { AlignLeft, ChevronRight, Sparkles } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import * as Empty from "#lib/components/ui/empty/index.js";
  import { renderMarkdown } from "#lib/markdown/render-markdown.js";
  import type { ReaderAnnotations } from "./reader-annotations.js";

  let { annotations, canGenerate }: {
    annotations: ReaderAnnotations;
    canGenerate: boolean;
  } = $props();

  let open = $state(false);
  let generating = $state(false);
  const renderedSummary = $derived(annotations.summary ? renderMarkdown(annotations.summary) : "");

  async function generate() {
    if (generating || annotations.busy || !canGenerate) return;
    generating = true;
    try {
      if (await annotations.onGenerateSummary()) open = true;
    } finally {
      generating = false;
    }
  }
</script>

{#if annotations.summary}
  <details bind:open class="group rounded-lg border bg-muted/60">
    <summary class="flex min-h-12 cursor-pointer list-none items-center gap-2 rounded-lg px-4 py-3 text-sm font-medium focus-visible:outline-2 focus-visible:outline-ring [&::-webkit-details-marker]:hidden">
      <AlignLeft class="size-4 shrink-0 text-muted-foreground" aria-hidden="true" />
      <span class="flex-1">摘要</span>
      <ChevronRight class="size-4 shrink-0 text-muted-foreground transition-transform group-open:rotate-90" aria-hidden="true" />
    </summary>
    <article class="typeset wrap-anywhere px-4 pb-5 text-[0.9375rem] sm:px-5 sm:text-base">
      <!-- eslint-disable-next-line svelte/no-at-html-tags -->
      {@html renderedSummary}
    </article>
  </details>
{:else}
  <Empty.Root class="flex-row flex-wrap justify-between border bg-muted/30 p-3">
    <Empty.Header class="flex-row text-left">
      <Empty.Media variant="icon" class="mb-0"><AlignLeft aria-hidden="true" /></Empty.Media>
      <div>
        <Empty.Title>尚未生成摘要</Empty.Title>
        {#if !canGenerate}<Empty.Description>请先提取文字稿</Empty.Description>{/if}
      </div>
    </Empty.Header>
    <Empty.Content class="w-auto">
      <Button variant="outline" size="sm" disabled={generating || annotations.busy || !canGenerate} onclick={generate}>
        {#if generating}
          <Spinner data-icon="inline-start" aria-label="正在生成摘要" />
          正在生成
        {:else}
          <Sparkles data-icon="inline-start" aria-hidden="true" />
          生成摘要
        {/if}
      </Button>
    </Empty.Content>
  </Empty.Root>
{/if}
