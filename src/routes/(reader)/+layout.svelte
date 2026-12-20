<script lang="ts">
  import { goto, invalidate } from "$app/navigation";
  import { page } from "$app/state";
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { getWorkspaceContext } from "#lib/workspace/workspace-context.js";
  import MobileReaderBar from "./mobile-reader-bar.svelte";
  import ReaderSidebar from "./reader-sidebar.svelte";
  import type { BookPreview, PodcastItem, YoutubeVideo } from "#lib/types.js";
  import type { ReaderNavigation } from "./reader-navigation.js";
  import { READER_DATA } from "./reader-annotations.js";

  let { children } = $props();
  const { workspace, openSettings, requestDelete } = getWorkspaceContext();

  const navigation = $derived.by<ReaderNavigation | null>(() => {
    const { book, chapter, episode, video }: {
      book?: BookPreview;
      chapter?: number;
      episode?: PodcastItem;
      video?: YoutubeVideo;
    } = page.data;
    if (book) {
      const cover = workspace.books.find((item) => item.book_id === book.book_id)?.cover_path;
      return {
        kind: "book",
        title: book.title,
        subtitle: book.authors.join("、"),
        image: cover ? convertFileSrc(cover) : undefined,
        count: `${book.chapters.length} 章`,
        selectionLabel: "选择章节",
        activeId: String(chapter),
        items: book.chapters.map((item, index) => ({
          id: String(index),
          title: item.title,
          select: () => void goto(`/books/${encodeURIComponent(book.book_id)}/${item.number}`),
        })),
      };
    }

    if (episode) {
      return {
        kind: "podcast",
        title: episode.show.title,
        subtitle: episode.show.author ?? undefined,
        image: episode.show.cover_url,
        count: `${episode.episodes.length} 期`,
        selectionLabel: "选择单集",
        activeId: episode.episode_id,
        items: episode.episodes.map((item) => ({
          id: item.episode_id,
          title: item.title,
          select: () => void goto(`/podcasts/${encodeURIComponent(item.episode_id)}`),
          removal: {
            label: "删除单集",
            request: () => requestDelete({ kind: "episode", id: item.episode_id, title: item.title }, async () => {
              if (page.params.episodeId !== episode.episode_id) return;
              if (item.episode_id === episode.episode_id) {
                const next = episode.episodes.find((other) => other.episode_id !== item.episode_id);
                await goto(next ? `/podcasts/${encodeURIComponent(next.episode_id)}` : "/", { replaceState: true });
              } else {
                await invalidate(READER_DATA);
              }
            }),
          },
        })),
      };
    }

    if (video) {
      const videos = workspace.videos.filter((item) => item.channel_id === video.channel_id);
      const channelVideos = videos.some((item) => item.video_id === video.video_id) ? videos : [...videos, video];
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
          select: () => void goto(`/videos/${encodeURIComponent(item.video_id)}`),
          removal: {
            label: "删除视频",
            request: () => requestDelete({ kind: "youtube", id: item.video_id, title: item.title }, async () => {
              if (page.params.videoId === item.video_id) await goto("/", { replaceState: true });
            }),
          },
        })),
      };
    }
    return null;
  });
</script>

<div class="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)] md:grid-cols-[15rem_minmax(0,1fr)] xl:grid-cols-[16rem_minmax(0,1fr)]">
  <ReaderSidebar {navigation} settings={workspace.settings} busy={workspace.busy} onGoHome={() => void goto("/")} onOpenSettings={openSettings} />
  <div class="flex min-h-0 min-w-0 flex-col overflow-hidden">
    <MobileReaderBar {navigation} busy={workspace.busy} onGoHome={() => void goto("/")} onOpenSettings={openSettings} />
    {@render children()}
  </div>
</div>
