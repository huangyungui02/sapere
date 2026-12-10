<script module lang="ts">
  export type PodcastItem = {
    episode_id: string;
    title: string;
    author: string | null;
    show_title: string | null;
    description: string | null;
  };

  export type PodcastPreview = PodcastItem & { audio_url: string | null };
</script>

<script lang="ts">
  let { episode, loading }: { episode: PodcastPreview; loading: boolean } = $props();
  let playbackFailed = $state(false);
</script>

<section aria-labelledby="episode-title" class="min-h-0 flex-1 overflow-auto overscroll-contain">
  <div class="mx-auto flex max-w-3xl flex-col gap-6 px-5 pt-7 pb-12 sm:px-10 sm:pt-10">
    <header class="flex flex-col gap-2">
      <h2 id="episode-title" class="text-2xl font-semibold tracking-tight wrap-anywhere sm:text-3xl">{episode.title}</h2>
      {#if episode.author || episode.show_title}
        <p class="text-sm wrap-anywhere text-muted-foreground">
          {episode.author || episode.show_title}{episode.author && episode.show_title && episode.show_title !== episode.author ? ` · ${episode.show_title}` : ""}
        </p>
      {/if}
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
          <p role="alert" class="text-sm text-destructive">无法播放缓存音频。</p>
        {/if}
      </div>
    {:else if !loading}
      <p class="text-sm text-muted-foreground">音频暂不可播放。可从左侧重新打开这期播客。</p>
    {/if}

    {#if episode.description}
      <section aria-labelledby="episode-description-title" class="flex flex-col gap-3 border-t pt-6">
        <h3 id="episode-description-title" class="text-lg font-semibold">本集介绍</h3>
        <p class="wrap-anywhere whitespace-pre-line text-base/7">{episode.description}</p>
      </section>
    {/if}
  </div>
</section>
