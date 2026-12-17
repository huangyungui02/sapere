<script lang="ts">
  import { ArrowLeft, Layers, Settings } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { BookPreview, PodcastItem, YoutubeVideo } from "#lib/types.js";

  let {
    book,
    podcast,
    video,
    channelVideos,
    selectedChapter,
    reviewMode,
    inboxPointCount,
    busy,
    inert = false,
    onGoHome,
    onSelectChapter,
    onSelectEpisode,
    onSelectVideo,
    onSelectReview,
    onOpenSettings,
  }: {
    book: BookPreview | null;
    podcast: PodcastItem | null;
    video: YoutubeVideo | null;
    channelVideos: YoutubeVideo[];
    selectedChapter: number | null;
    reviewMode: boolean;
    inboxPointCount: number;
    busy: boolean;
    inert?: boolean;
    onGoHome: () => void;
    onSelectChapter: (index: number | null) => void;
    onSelectEpisode: (episodeId: string) => void;
    onSelectVideo: (videoId: string) => void;
    onSelectReview: () => void;
    onOpenSettings: () => void;
  } = $props();

  const mediaItems = $derived(
    podcast
      ? podcast.episodes.map((item) => ({ id: item.episode_id, title: item.title }))
      : channelVideos.map((item) => ({ id: item.video_id, title: item.title })),
  );
  const mediaLabel = $derived(podcast ? "选择单集" : "选择视频");
</script>

<div class="flex shrink-0 items-center justify-between gap-2 border-b bg-muted/35 px-3 py-2 md:hidden" {inert}>
  <div class="flex min-w-0 flex-1 items-center gap-1.5">
    <Button variant="ghost" size="sm" disabled={busy} onclick={onGoHome}>
      <ArrowLeft data-icon="inline-start" aria-hidden="true" />
      资料库
    </Button>
    {#if book}
      <select
        aria-label="选择章节"
        class="h-8 min-w-0 flex-1 truncate rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-2 focus-visible:outline-ring"
        value={reviewMode ? "__review__" : (selectedChapter ?? "")}
        onchange={(event) => {
          const value = event.currentTarget.value;
          if (value === "__review__") return;
          onSelectChapter(value === "" ? null : Number(value));
        }}
      >
        {#if reviewMode}
          <option value="__review__" disabled>选择章节</option>
        {/if}
        <option value="">全书概览</option>
        {#each book.chapters as item, index (item.number)}
          <option value={index}>{item.title}</option>
        {/each}
      </select>
    {:else if podcast || video}
      <select
        aria-label={mediaLabel}
        class="h-8 min-w-0 flex-1 truncate rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-2 focus-visible:outline-ring"
        value={reviewMode ? "" : podcast?.episode_id ?? video?.video_id}
        disabled={busy}
        onchange={(event) => {
          const value = event.currentTarget.value;
          if (podcast) onSelectEpisode(value);
          else onSelectVideo(value);
        }}
      >
        {#if reviewMode}
          <option value="" disabled>{mediaLabel}</option>
        {/if}
        {#each mediaItems as item (item.id)}
          <option value={item.id}>{item.title}</option>
        {/each}
      </select>
    {/if}
  </div>

  <div class="flex shrink-0 items-center gap-1">
    <Button
      variant={reviewMode ? "secondary" : "ghost"}
      size="sm"
      disabled={busy}
      onclick={onSelectReview}
    >
      <Layers data-icon="inline-start" aria-hidden="true" />
      <span>回顾</span>
      {#if inboxPointCount > 0}
        <span class="rounded-full bg-primary/10 px-1.5 py-0.5 text-[0.6875rem] font-medium leading-none tabular-nums text-primary">
          {inboxPointCount}
        </span>
      {/if}
    </Button>
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label="设置"
      title="设置"
      onclick={onOpenSettings}
    >
      <Settings aria-hidden="true" />
    </Button>
  </div>
</div>
