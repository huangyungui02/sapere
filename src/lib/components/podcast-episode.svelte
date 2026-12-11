<script lang="ts">
  import { Check, Copy, FileText, Sparkles } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { PodcastItem } from "#lib/types.js";

  let {
    episode,
    loading,
    onExtract,
  }: {
    episode: PodcastItem;
    loading: boolean;
    onExtract: () => void;
  } = $props();
  let playbackFailed = $state(false);
  let copied = $state(false);

  async function copyTranscript() {
    if (!episode.transcript) return;
    try {
      await navigator.clipboard.writeText(episode.transcript);
      copied = true;
      setTimeout(() => {
        copied = false;
      }, 2000);
    } catch {
      copied = false;
    }
  }
</script>

<div
  class={[
    "min-h-0 flex-1",
    episode.transcript
      ? "grid grid-cols-1 overflow-y-auto lg:grid-cols-[minmax(0,1fr)_minmax(0,1.25fr)] lg:overflow-hidden"
      : "flex flex-col overflow-hidden",
  ]}
>
  <section
    aria-labelledby="episode-title"
    class={[
      "min-w-0",
      episode.transcript
        ? "lg:min-h-0 lg:overflow-y-auto lg:overscroll-contain"
        : "min-h-0 flex-1 overflow-auto overscroll-contain",
    ]}
  >
    <div
      class={[
        "mx-auto flex flex-col gap-6 px-5 pt-7 pb-12 sm:px-8 sm:pt-9",
        episode.transcript ? "max-w-2xl" : "max-w-3xl sm:px-10 sm:pt-10",
      ]}
    >
      <header class="flex flex-col gap-3">
        <div class="flex flex-wrap items-start justify-between gap-3">
          <div class="min-w-0 flex-1">
            <h2 id="episode-title" class="text-2xl font-semibold tracking-tight wrap-anywhere sm:text-3xl">{episode.title}</h2>
            {#if episode.author || episode.show_title}
              <p class="mt-2 text-sm wrap-anywhere text-muted-foreground">
                {episode.author || episode.show_title}{episode.author && episode.show_title && episode.show_title !== episode.author ? ` · ${episode.show_title}` : ""}
              </p>
            {/if}
          </div>
          <Button
            variant="outline"
            size="sm"
            disabled={loading}
            onclick={onExtract}
          >
            <Sparkles data-icon="inline-start" aria-hidden="true" />
            {episode.analysis ? "重新提取" : "提取要点"}
          </Button>
        </div>
      </header>

      {#if episode.audio_url}
        <div class="flex flex-col gap-2">
          <audio
            src={episode.audio_url}
            controls
            preload="metadata"
            aria-label="播放本集播客"
            class="w-full"
            onerror={() => (playbackFailed = true)}
            onloadedmetadata={() => (playbackFailed = false)}
          ></audio>
          {#if playbackFailed}
            <p role="alert" class="text-sm text-destructive">无法播放音频，请检查网络连接。</p>
          {/if}
        </div>
      {:else if !loading}
        <p class="text-sm text-muted-foreground">音频暂不可播放。可从左侧重新打开这期播客。</p>
      {/if}

      {#if episode.analysis?.summary}
        <section aria-labelledby="episode-summary-title" class="flex flex-col gap-3 border-t pt-6">
          <h3 id="episode-summary-title" class="text-lg font-semibold">摘要</h3>
          <p class="wrap-anywhere whitespace-pre-line text-base/7">{episode.analysis.summary}</p>
        </section>
      {/if}

      {#if episode.analysis?.points.length}
        <aside
          aria-labelledby="episode-points-title"
          class="rounded-xl border bg-muted/40 px-4 py-4 sm:px-5"
        >
          <h3 id="episode-points-title" class="mb-2.5 flex items-center gap-2 text-sm font-semibold">
            <Sparkles size={15} class="text-muted-foreground" aria-hidden="true" />
            核心要点
          </h3>
          <ul class="flex list-disc flex-col gap-2 ps-5 text-sm leading-relaxed wrap-anywhere marker:text-muted-foreground">
            {#each episode.analysis.points as point, index (`${index}:${point}`)}
              <li>{point}</li>
            {/each}
          </ul>
        </aside>
      {/if}

      {#if episode.description}
        <section aria-labelledby="episode-description-title" class="flex flex-col gap-3 border-t pt-6">
          <h3 id="episode-description-title" class="text-lg font-semibold">本集介绍</h3>
          <p class="wrap-anywhere whitespace-pre-line text-base/7">{episode.description}</p>
        </section>
      {/if}
    </div>
  </section>

  {#if episode.transcript}
    <aside
      aria-labelledby="episode-transcript-title"
      class="flex min-w-0 flex-col border-t bg-muted/20 lg:min-h-0 lg:border-t-0 lg:border-l"
    >
      <div class="flex h-14 shrink-0 items-center justify-between gap-3 border-b bg-background/80 px-5">
        <div class="flex items-center gap-2">
          <FileText size={16} aria-hidden="true" class="text-muted-foreground" />
          <h3 id="episode-transcript-title" class="text-sm font-semibold">转录文本</h3>
          <span class="text-xs tabular-nums text-muted-foreground">
            约 {episode.transcript.length.toLocaleString("zh-CN")} 字
          </span>
        </div>
        <Button variant="ghost" size="sm" onclick={copyTranscript}>
          {#if copied}
            <Check data-icon="inline-start" aria-hidden="true" />
            已复制
          {:else}
            <Copy data-icon="inline-start" aria-hidden="true" />
            复制
          {/if}
        </Button>
      </div>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (The transcript pane must be keyboard-scrollable.) -->
      <div
        tabindex="0"
        class="min-h-0 flex-1 overflow-y-auto overscroll-contain outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
      >
        <div class="mx-auto max-w-3xl px-5 py-6 text-[0.9375rem]/7 wrap-anywhere whitespace-pre-line sm:px-8 sm:py-7 sm:text-base/7">
          {episode.transcript}
        </div>
      </div>
    </aside>
  {/if}
</div>
