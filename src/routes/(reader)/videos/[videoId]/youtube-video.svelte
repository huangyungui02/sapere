<script lang="ts">
  import { snapshot } from "$app/navigation";
  import { Play } from "@lucide/svelte";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import ReaderLayout from "../../reader-layout.svelte";
  import type { GeminiModelInfo, YoutubeVideo } from "#lib/types.js";
  import type { ReaderAnnotations } from "../../reader-annotations.js";

  let { video, models, busy, annotations, onPlay, onExtractTranscript }: {
    video: YoutubeVideo;
    models: GeminiModelInfo[];
    busy: boolean;
    annotations: ReaderAnnotations;
    onPlay: (videoId: string) => Promise<string | null>;
    onExtractTranscript: (videoId: string) => void;
  } = $props();

  let thumbnailFailed = $state(false);
  let playerUrl = $state<string | null>(null);
  const loadingPlayer = $derived(annotations.pending?.kind === "load-player");
  snapshot({ id: "video-player", capture: () => playerUrl, restore: (url) => (playerUrl = url) });
</script>

<ReaderLayout
  title={video.title}
  source={{ kind: "video", video_id: video.video_id }}
  {models}
  {annotations}
  media={{
    segments: video.transcript,
    busy,
    progress: annotations.pending?.kind === "extract-transcript" ? annotations.pending.message : null,
    onExtract: () => onExtractTranscript(video.video_id),
  }}
>
  {#snippet leading()}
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
        aria-label={loadingPlayer ? "正在加载播放器" : "在 Sapere 中播放"}
        title={loadingPlayer ? "正在加载播放器" : "在 Sapere 中播放"}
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
          {#if loadingPlayer}<Spinner class="size-6" />{:else}<Play class="ml-0.5 size-6" fill="currentColor" aria-hidden="true" />{/if}
        </span>
      </button>
    {/if}
  {/snippet}

  {#if video.description}
    <section aria-labelledby="video-description" class="flex flex-col gap-3 border-t pt-6">
      <h2 id="video-description" class="text-lg font-semibold">视频简介</h2>
      <p class="wrap-anywhere whitespace-pre-wrap text-base/7">{video.description}</p>
    </section>
  {/if}
</ReaderLayout>
