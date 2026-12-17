<script lang="ts">
  import { Play, Trash2 } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import ReaderPanel from "#lib/features/content-chat/reader-panel.svelte";
  import ReaderPanelToggle from "#lib/features/content-chat/reader-panel-toggle.svelte";
  import type { GeminiModelInfo, YoutubeVideo } from "#lib/types.js";

  let { video, models, busy, onPlay, onExtractTranscript, onDelete }: {
    video: YoutubeVideo;
    models: GeminiModelInfo[];
    busy: boolean;
    onPlay: (videoId: string) => Promise<string | null>;
    onExtractTranscript: (videoId: string) => void;
    onDelete: (video: YoutubeVideo) => void;
  } = $props();

  let thumbnailFailed = $state(false);
  let playerUrl = $state<string | null>(null);
  let panelExpanded = $state(true);
</script>

<div
  class={[
    "min-h-0 flex-1",
    panelExpanded
      ? "grid grid-cols-1 overflow-y-auto lg:grid-cols-[minmax(0,3fr)_minmax(0,2fr)] lg:overflow-hidden"
      : "flex flex-col overflow-hidden",
  ]}
>
  <article
    class={[
      "min-w-0",
      panelExpanded
        ? "lg:min-h-0 lg:overflow-y-auto lg:overscroll-contain"
        : "min-h-0 flex-1 overflow-y-auto overscroll-contain",
    ]}
  >
    <div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-5 py-7 sm:px-8 sm:py-9">
      <header class="flex flex-wrap items-start justify-between gap-3">
        <div class="min-w-0 flex-1">
          <h1 class="text-2xl font-semibold tracking-tight wrap-anywhere sm:text-3xl">{video.title}</h1>
          <p class="mt-2 text-sm text-muted-foreground">{video.channel}</p>
        </div>
        <div class="flex items-center gap-2">
          <Button variant="ghost" size="icon" disabled={busy} aria-label="删除视频" title="删除视频" onclick={() => onDelete(video)}>
            <Trash2 aria-hidden="true" />
          </Button>
          <ReaderPanelToggle
            panelId="video-reader-panel"
            expanded={panelExpanded}
            onToggle={() => (panelExpanded = !panelExpanded)}
          />
        </div>
      </header>

      {#if playerUrl}
        <iframe
          src={playerUrl}
          title={video.title}
          class="aspect-video min-h-[200px] w-full rounded-lg bg-black"
          allow="autoplay *; encrypted-media *; picture-in-picture *; fullscreen *"
          allowfullscreen
          sandbox="allow-scripts allow-same-origin allow-presentation allow-popups allow-popups-to-escape-sandbox"
        ></iframe>
      {:else}
        <button
          type="button"
          class="group relative grid aspect-video min-h-[200px] w-full place-items-center overflow-hidden rounded-lg border bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:opacity-50"
          aria-label="在 Sapere 中播放"
          title="在 Sapere 中播放"
          disabled={busy}
          onclick={async () => (playerUrl = await onPlay(video.video_id))}
        >
          {#if !thumbnailFailed}
            <img
              src={`https://i.ytimg.com/vi/${video.video_id}/hqdefault.jpg`}
              alt=""
              class="absolute inset-0 size-full object-cover"
              onerror={() => (thumbnailFailed = true)}
            />
          {/if}
          <span class="relative grid size-14 place-items-center rounded-full bg-primary text-primary-foreground shadow-md transition-transform group-hover:scale-105">
            <Play class="ml-0.5 size-6" fill="currentColor" aria-hidden="true" />
          </span>
        </button>
      {/if}

      {#if video.description}
        <section aria-labelledby="video-description" class="space-y-2 border-t pt-5">
          <h2 id="video-description" class="text-sm font-semibold">视频简介</h2>
          <p class="text-sm leading-relaxed wrap-anywhere whitespace-pre-wrap">{video.description}</p>
        </section>
      {/if}
    </div>
  </article>

  <ReaderPanel
    id="video-reader-panel"
    expanded={panelExpanded}
    source={{ kind: "video", video_id: video.video_id }}
    {models}
    media={{
      segments: video.transcript,
      busy,
      onExtract: () => onExtractTranscript(video.video_id),
    }}
  />
</div>
