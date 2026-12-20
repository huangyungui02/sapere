<script lang="ts">
  import { goto } from "$app/navigation";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { untrack } from "svelte";
  import MobileReaderBar from "#lib/components/mobile-reader-bar.svelte";
  import ReaderSidebar from "#lib/components/reader-sidebar.svelte";
  import type { ReaderNavigation } from "#lib/components/reader-navigation.js";
  import BookReader from "#lib/features/book/book-reader.svelte";
  import PodcastEpisode from "#lib/features/podcast/podcast-episode.svelte";
  import YoutubeVideoDetail from "#lib/features/youtube/youtube-video.svelte";
  import type { BookPreview, PodcastItem, YoutubeVideo } from "#lib/types.js";
  import { getWorkspaceContext } from "./workspace-context.js";

  let { reader }: { reader: { kind: "book"; book: BookPreview; chapter: number } | { kind: "podcast"; episode: PodcastItem } | { kind: "video"; video: YoutubeVideo } } = $props();
  const { workspace, openSettings, requestDelete } = getWorkspaceContext();
  function showReader(current: typeof reader) {
    if (current.kind === "book") workspace.showBook(current.book, current.chapter);
    else if (current.kind === "podcast") workspace.showPodcast(current.episode);
    else workspace.showVideo(current.video);
  }

  let previousReader = untrack(() => reader);
  untrack(() => showReader(previousReader));
  $effect.pre(() => {
    const current = reader;
    if (current !== previousReader) {
      previousReader = current;
      untrack(() => showReader(current));
    }
  });

  const navigation = $derived.by<ReaderNavigation | null>(() => {
    const { preview, podcast, video } = workspace;
    if (preview) {
      const cover = workspace.books.find((book) => book.book_id === preview.book_id)?.cover_path;

      return {
        kind: "book",
        title: preview.title,
        subtitle: preview.authors.join("、"),
        image: cover ? convertFileSrc(cover) : undefined,
        count: `${preview.chapters.length} 章`,
        selectionLabel: "选择章节",
        activeId: String(workspace.selectedChapter),
        items: preview.chapters.map((chapter, index) => ({
          id: String(index),
          title: chapter.title,
          select: () => void goto(`/books/${encodeURIComponent(preview.book_id)}/${chapter.number}`),
        })),
      };
    }

    if (podcast) {
      return {
        kind: "podcast",
        title: podcast.show.title,
        subtitle: podcast.show.author ?? undefined,
        image: podcast.show.cover_url,
        count: `${podcast.episodes.length} 期`,
        selectionLabel: "选择单集",
        activeId: podcast.episode_id,
        items: podcast.episodes.map((episode) => ({
          id: episode.episode_id,
          title: episode.title,
          select: () => void workspace.loadPodcast({ episodeId: episode.episode_id }),
          removal: {
            label: "删除单集",
            request: () => requestDelete({ kind: "episode", id: episode.episode_id, title: episode.title }),
          },
        })),
      };
    }

    if (video) {
      const { channelVideos } = workspace;
      return {
        kind: "video",
        title: video.channel,
        image: video.channel_avatar_url ?? channelVideos.find((item) => item.channel_avatar_url)?.channel_avatar_url,
        count: `${channelVideos.length} 部`,
        selectionLabel: "选择视频",
        activeId: video.video_id,
        items: channelVideos.map((item) => ({
          id: item.video_id,
          title: item.title,
          select: () => void workspace.loadYoutube({ videoId: item.video_id }),
          removal: {
            label: "删除视频",
            request: () => requestDelete({ kind: "youtube", id: item.video_id, title: item.title }),
          },
        })),
      };
    }

    return null;
  });

</script>

<div class="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)] md:grid-cols-[15rem_minmax(0,1fr)] xl:grid-cols-[16rem_minmax(0,1fr)]">
  <ReaderSidebar
    {navigation}
    settings={workspace.settings}
    busy={workspace.busy}
    onGoHome={() => void goto("/")}
    onOpenSettings={openSettings}
  />
  <div class="flex min-h-0 min-w-0 flex-col overflow-hidden">
    <MobileReaderBar {navigation} busy={workspace.busy} onGoHome={() => void goto("/")} onOpenSettings={openSettings} />
    {#if workspace.preview}
      <BookReader book={workspace.preview} models={workspace.geminiModels} selected={workspace.selectedChapter} annotations={workspace.readerAnnotations} />
    {:else if workspace.video}
      <YoutubeVideoDetail
        video={workspace.video} models={workspace.geminiModels} busy={workspace.busy} annotations={workspace.readerAnnotations}
        onPlay={(videoId) => workspace.loadYoutubePlayer(videoId)}
        onExtractTranscript={(videoId) => workspace.extractYoutubeTranscript(videoId)}
      />
    {:else if workspace.podcast}
      <PodcastEpisode
        episode={workspace.podcast} models={workspace.geminiModels} loading={workspace.busy} annotations={workspace.readerAnnotations}
        onExtractTranscript={() => workspace.podcast && void workspace.extractPodcast(workspace.podcast)}
      />
    {/if}
  </div>
</div>
