<script lang="ts">
  import { snapshot } from "$app/navigation";
  import ReaderLayout from "../../reader-layout.svelte";
  import { Headphones } from "@lucide/svelte";
  import EmptyState from "#lib/components/empty-state.svelte";
  import type { GeminiModelInfo, PodcastItem } from "#lib/types.js";
  import type { ReaderAnnotations } from "../../reader-annotations.js";

  let {
    episode,
    models,
    loading,
    annotations,
    onExtractTranscript,
  }: {
    episode: PodcastItem;
    models: GeminiModelInfo[];
    loading: boolean;
    annotations: ReaderAnnotations;
    onExtractTranscript: () => void;
  } = $props();
  let playbackFailed = $state(false);
  let audioEl = $state<HTMLAudioElement>();
  let resumeTime: number | null = null;
  function restoreTime() {
    if (audioEl && resumeTime !== null && audioEl.readyState > 0) {
      audioEl.currentTime = Math.min(resumeTime, Number.isFinite(audioEl.duration) ? audioEl.duration : resumeTime);
      resumeTime = null;
    }
  }
  snapshot({ id: "podcast-time", capture: () => audioEl?.currentTime ?? 0, restore: (time) => { resumeTime = time; restoreTime(); } });

  function seekTo(secs: number) {
    if (!audioEl || !episode.audio_url) return;
    audioEl.currentTime = secs;
    void audioEl.play().catch(() => {});
  }
</script>

<ReaderLayout
  title={episode.title}
  {annotations}
  source={{ kind: "podcast", episode_id: episode.episode_id }}
  {models}
  media={{
    segments: episode.transcript,
    busy: loading,
    progress: annotations.pending?.kind === "extract-transcript" ? annotations.pending.message : null,
    onExtract: onExtractTranscript,
    onSeek: episode.audio_url ? seekTo : undefined,
  }}
>
  {#snippet leading()}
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
          onloadedmetadata={() => { playbackFailed = false; restoreTime(); }}
        ></audio>
        {#if playbackFailed}
          <p role="alert" class="text-sm text-destructive">无法播放音频，请检查网络连接。</p>
        {/if}
      </div>
    {:else if !loading}
      <EmptyState icon={Headphones} title="音频暂不可播放" description="可从左侧重新打开这期播客。" class="border p-4" />
    {/if}
  {/snippet}

  {#if episode.description}
    <section aria-labelledby="episode-description-title" class="flex flex-col gap-3 border-t pt-6">
      <h2 id="episode-description-title" class="text-lg font-semibold">本集介绍</h2>
      <p class="wrap-anywhere whitespace-pre-line text-base/7">{episode.description}</p>
    </section>
  {/if}
</ReaderLayout>
