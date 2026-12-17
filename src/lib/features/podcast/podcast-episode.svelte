<script lang="ts">
  import { Sparkles } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import ReaderLayout from "#lib/components/reader-layout.svelte";
  import type { GeminiModelInfo, PodcastItem } from "#lib/types.js";

  let {
    episode,
    models,
    loading,
    onExtract,
    onExtractTranscript,
  }: {
    episode: PodcastItem;
    models: GeminiModelInfo[];
    loading: boolean;
    onExtract: () => void;
    onExtractTranscript: () => void;
  } = $props();
  let playbackFailed = $state(false);
  let audioEl = $state<HTMLAudioElement>();

  function seekTo(secs: number) {
    if (!audioEl || !episode.audio_url) return;
    audioEl.currentTime = secs;
    void audioEl.play().catch(() => {});
  }
</script>

<ReaderLayout
  title={episode.title}
  points={episode.analysis?.points}
  source={{ kind: "podcast", episode_id: episode.episode_id }}
  {models}
  media={{
    segments: episode.transcript,
    busy: loading,
    onExtract: onExtractTranscript,
    onSeek: episode.audio_url ? seekTo : undefined,
  }}
>
  {#if !episode.analysis}
    <div>
      <Button variant="outline" size="sm" disabled={loading} onclick={onExtract}>
        <Sparkles data-icon="inline-start" aria-hidden="true" />
        提取要点
      </Button>
    </div>
  {/if}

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
      <h2 id="episode-summary-title" class="text-lg font-semibold">摘要</h2>
      <p class="wrap-anywhere whitespace-pre-line text-base/7">{episode.analysis.summary}</p>
    </section>
  {/if}

  {#if episode.description}
    <section aria-labelledby="episode-description-title" class="flex flex-col gap-3 border-t pt-6">
      <h2 id="episode-description-title" class="text-lg font-semibold">本集介绍</h2>
      <p class="wrap-anywhere whitespace-pre-line text-base/7">{episode.description}</p>
    </section>
  {/if}
</ReaderLayout>
