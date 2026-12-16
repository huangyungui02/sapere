<script lang="ts">
  import { FileText, Sparkles } from "@lucide/svelte";
  import { tick } from "svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import TranscriptPane from "#lib/components/transcript-pane.svelte";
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
  let transcriptCollapsed = $state(false);
  let audioEl = $state<HTMLAudioElement>();

  const hasTranscript = $derived(Boolean(episode.transcript?.length));
  const showTranscript = $derived(hasTranscript && !transcriptCollapsed);
  const author = $derived(episode.author ?? episode.show.author);
  const cover = $derived(episode.cover_url ?? episode.show.cover_url);
  async function setTranscriptCollapsed(collapsed: boolean) {
    transcriptCollapsed = collapsed;
    await tick();
    document.getElementById(
      collapsed ? "expand-episode-transcript" : "episode-transcript-pane-collapse",
    )?.focus();
  }

  function seekTo(secs: number) {
    if (!audioEl || !episode.audio_url) return;
    audioEl.currentTime = secs;
    void audioEl.play().catch(() => {});
  }
</script>

<div
  class={[
    "min-h-0 flex-1",
    showTranscript
      ? "grid grid-cols-1 overflow-y-auto lg:grid-cols-[minmax(0,1fr)_minmax(0,1.25fr)] lg:overflow-hidden"
      : "flex flex-col overflow-hidden",
  ]}
>
  <section
    aria-labelledby="episode-title"
    class={[
      "min-w-0",
      showTranscript
        ? "lg:min-h-0 lg:overflow-y-auto lg:overscroll-contain"
        : "min-h-0 flex-1 overflow-auto overscroll-contain",
    ]}
  >
    <div
      class={[
        "mx-auto flex flex-col gap-6 px-5 pt-7 pb-12 sm:px-8 sm:pt-9",
        showTranscript ? "max-w-2xl" : "max-w-3xl sm:px-10 sm:pt-10",
      ]}
    >
      <header class="flex flex-col gap-3">
        <div class="flex flex-wrap items-start justify-between gap-3">
          {#if cover}
            <img src={cover} alt="" class="size-12 shrink-0 rounded-md object-cover sm:size-14" />
          {/if}
          <div class="min-w-0 flex-1">
            <h2 id="episode-title" class="text-2xl font-semibold tracking-tight wrap-anywhere sm:text-3xl">{episode.title}</h2>
            <p class="mt-2 text-sm wrap-anywhere text-muted-foreground">
              {episode.show.title}{author && author !== episode.show.title ? ` · ${author}` : ""}
            </p>
          </div>
          {#if hasTranscript && transcriptCollapsed}
            <Button
              id="expand-episode-transcript"
              variant="outline"
              size="sm"
              aria-controls="episode-transcript-pane"
              aria-expanded={false}
              onclick={() => setTranscriptCollapsed(false)}
            >
              <FileText data-icon="inline-start" aria-hidden="true" />
              展开文字稿
            </Button>
          {/if}
          {#if !episode.analysis}
            <Button variant="outline" size="sm" disabled={loading} onclick={onExtract}>
              <Sparkles data-icon="inline-start" aria-hidden="true" />
              提取要点
            </Button>
          {/if}
        </div>
      </header>

      {#if episode.audio_url}
        <div class="flex flex-col gap-2">
          <audio
            bind:this={audioEl}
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

  {#if episode.transcript?.length}
    <TranscriptPane
      id="episode-transcript-pane"
      segments={episode.transcript}
      expanded={showTranscript}
      onCollapse={() => setTranscriptCollapsed(true)}
      onSeek={episode.audio_url ? seekTo : undefined}
    />
  {/if}
</div>
