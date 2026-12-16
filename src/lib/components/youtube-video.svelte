<script lang="ts">
  import { Play } from "@lucide/svelte";
  import type { YoutubeVideo } from "#lib/types.js";

  let { video, busy, onPlay }: {
    video: YoutubeVideo;
    busy: boolean;
    onPlay: (videoId: string) => Promise<string | null>;
  } = $props();

  let thumbnailFailed = $state(false);
  let playerUrl = $state<string | null>(null);
</script>

<div class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
  <article class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-5 py-7 sm:px-8 sm:py-9">
    <header>
      <h1 class="text-2xl font-semibold tracking-tight wrap-anywhere sm:text-3xl">{video.title}</h1>
      <p class="mt-2 text-sm text-muted-foreground">{video.channel}</p>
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
  </article>
</div>
