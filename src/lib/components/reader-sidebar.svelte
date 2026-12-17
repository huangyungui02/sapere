<script lang="ts">
  import { ArrowLeft, Layers, List, Settings, Sparkles, Trash2 } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as ContextMenu from "#lib/components/ui/context-menu/index.js";
  import type { BookPreview, EpisodeListItem, PodcastItem, SettingsView, YoutubeVideo } from "#lib/types.js";

  let {
    book,
    podcast,
    video,
    channelVideos,
    selectedChapter,
    reviewActive,
    inboxPointCount,
    settings,
    busy,
    inert = false,
    onGoHome,
    onSelectReview,
    onSelectChapter,
    onSelectEpisode,
    onDeleteEpisode,
    onSelectVideo,
    onDeleteVideo,
    onOpenSettings,
  }: {
    book: BookPreview | null;
    podcast: PodcastItem | null;
    video: YoutubeVideo | null;
    channelVideos: YoutubeVideo[];
    selectedChapter: number | null;
    reviewActive: boolean;
    inboxPointCount: number;
    settings: SettingsView | null;
    busy: boolean;
    inert?: boolean;
    onGoHome: () => void;
    onSelectReview: () => void;
    onSelectChapter: (index: number | null) => void;
    onSelectEpisode: (episodeId: string) => void;
    onDeleteEpisode: (episode: EpisodeListItem) => void;
    onSelectVideo: (videoId: string) => void;
    onDeleteVideo: (video: YoutubeVideo) => void;
    onOpenSettings: () => void;
  } = $props();

  const hasGeminiKey = $derived(
    Boolean(settings?.has_saved_gemini_api_key || settings?.has_env_gemini_api_key),
  );
  const activeChapterNumber = $derived(
    book && selectedChapter !== null ? book.chapters[selectedChapter]?.number : undefined,
  );
  const mediaTitle = $derived(podcast?.show.title ?? video?.channel);
  const activeMediaId = $derived(podcast?.episode_id ?? video?.video_id);
  const mediaItems = $derived(
    podcast
      ? podcast.episodes.map((item) => ({
          id: item.episode_id,
          title: item.title,
          select: () => onSelectEpisode(item.episode_id),
          remove: () => onDeleteEpisode(item),
        }))
      : channelVideos.map((item) => ({
          id: item.video_id,
          title: item.title,
          select: () => onSelectVideo(item.video_id),
          remove: () => onDeleteVideo(item),
        })),
  );
</script>

<aside
  class="hidden min-h-0 min-w-0 flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground md:flex"
  aria-label="侧边导航"
  {inert}
>
  <div class="flex shrink-0 flex-col gap-1 border-b border-sidebar-border p-2.5">
    <Button
      variant="ghost"
      class="w-full justify-start"
      disabled={busy}
      onclick={onGoHome}
    >
      <ArrowLeft data-icon="inline-start" aria-hidden="true" />
      资料库
    </Button>

    <Button
      variant={reviewActive ? "secondary" : "ghost"}
      class="w-full justify-between"
      aria-current={reviewActive ? "page" : undefined}
      disabled={busy}
      onclick={onSelectReview}
    >
      <span class="flex items-center gap-2">
        <Layers size={15} aria-hidden="true" class="text-muted-foreground" />
        认知回顾
      </span>
      {#if inboxPointCount > 0}
        <span class="rounded-full bg-primary/10 px-1.5 py-0.5 text-xs font-medium tabular-nums text-primary">
          {inboxPointCount}
        </span>
      {/if}
    </Button>
  </div>

  {#if book}
    <div class="flex h-11 shrink-0 items-center justify-between px-4">
      <h2 id="contents-title" class="flex items-center gap-2 text-xs font-semibold text-muted-foreground">
        <List size={14} aria-hidden="true" />
        章节目录
      </h2>
      <span class="text-xs tabular-nums text-muted-foreground">{book.chapters.length} 章</span>
    </div>

    <nav
      class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-2.5 pb-3"
      aria-labelledby="contents-title"
    >
      <ul class="flex flex-col gap-1">
        <li>
          <Button
            variant={!reviewActive && selectedChapter === null ? "secondary" : "ghost"}
            class="w-full justify-start"
            aria-current={!reviewActive && selectedChapter === null ? "true" : undefined}
            onclick={() => onSelectChapter(null)}
          >
            <Sparkles data-icon="inline-start" aria-hidden="true" />
            全书概览
          </Button>
        </li>
        {#each book.chapters as item, index (item.number)}
          <li>
            <Button
              variant={!reviewActive && item.number === activeChapterNumber ? "secondary" : "ghost"}
              class="h-auto w-full justify-start py-2 text-left whitespace-normal"
              aria-current={!reviewActive && item.number === activeChapterNumber ? "true" : undefined}
              title={item.title}
              onclick={() => onSelectChapter(index)}
            >
              <span class="line-clamp-2 wrap-anywhere">{item.title}</span>
            </Button>
          </li>
        {/each}
      </ul>
    </nav>
  {:else if mediaTitle}
    <div class="flex min-w-0 shrink-0 items-center justify-between gap-2 px-4 py-3">
      <h2 id="media-list-title" class="truncate text-xs font-semibold" title={mediaTitle}>
        {mediaTitle}
      </h2>
      <span class="shrink-0 text-xs tabular-nums text-muted-foreground">{mediaItems.length} {podcast ? "期" : "部"}</span>
    </div>
    <nav
      class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-2.5 pb-3"
      aria-labelledby="media-list-title"
    >
      <ul class="flex flex-col gap-1">
        {#each mediaItems as item (item.id)}
          {@const selected = !reviewActive && item.id === activeMediaId}
          <li>
            <ContextMenu.Root>
              <ContextMenu.Trigger class="block w-full">
                <Button
                  variant={selected ? "secondary" : "ghost"}
                  class="h-auto w-full justify-start py-2 text-left whitespace-normal"
                  aria-current={selected ? "true" : undefined}
                  disabled={busy}
                  title={item.title}
                  onclick={item.select}
                >
                  <span class="line-clamp-2 wrap-anywhere">{item.title}</span>
                </Button>
              </ContextMenu.Trigger>
              <ContextMenu.Content>
                <ContextMenu.Item
                  variant="destructive"
                  disabled={busy}
                  onSelect={item.remove}
                >
                  <Trash2 aria-hidden="true" />
                  {podcast ? "删除单集" : "删除视频"}
                </ContextMenu.Item>
              </ContextMenu.Content>
            </ContextMenu.Root>
          </li>
        {/each}
      </ul>
    </nav>
  {:else}
    <div class="flex-1"></div>
  {/if}

  <div class="shrink-0 border-t border-sidebar-border p-2.5">
    <Button
      variant="ghost"
      size="sm"
      class="w-full justify-between text-muted-foreground hover:text-foreground"
      onclick={onOpenSettings}
    >
      <span class="flex items-center gap-2">
        <Settings size={15} aria-hidden="true" />
        设置
      </span>
      <span class="text-xs font-normal text-muted-foreground">
        {hasGeminiKey ? "Gemini 已配置" : "未配置"}
      </span>
    </Button>
  </div>
</aside>
