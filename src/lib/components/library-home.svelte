<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { BookOpenText, Layers, Plus, Podcast, Settings, Trash2, Video } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as ContextMenu from "#lib/components/ui/context-menu/index.js";
  import type { Book, PodcastMetadata, SettingsView, YoutubeVideo } from "#lib/types.js";

  let {
    books,
    podcasts,
    videos,
    inboxPointCount,
    settings,
    busy,
    onImportEpub,
    onAddPodcast,
    onAddYoutube,
    onOpenSettings,
    onSelectReview,
    onSelectBook,
    onSelectPodcast,
    onSelectYoutube,
    onDeleteBook,
    onDeletePodcast,
    onDeleteYoutube,
  }: {
    books: Book[];
    podcasts: PodcastMetadata[];
    videos: YoutubeVideo[];
    inboxPointCount: number;
    settings: SettingsView | null;
    busy: boolean;
    onImportEpub: () => void;
    onAddPodcast: () => void;
    onAddYoutube: () => void;
    onOpenSettings: () => void;
    onSelectReview: () => void;
    onSelectBook: (bookId: string) => void;
    onSelectPodcast: (podcastId: string) => void;
    onSelectYoutube: (videoId: string) => void;
    onDeleteBook: (book: Book) => void;
    onDeletePodcast: (podcast: PodcastMetadata) => void;
    onDeleteYoutube: (video: YoutubeVideo) => void;
  } = $props();

  let failedCovers = $state<Record<string, true>>({});

  const hasGeminiKey = $derived(
    Boolean(settings?.has_saved_gemini_api_key || settings?.has_env_gemini_api_key),
  );

  const summaryText = $derived.by(() => {
    const parts: string[] = [];
    if (books.length) parts.push(`${books.length} 本书`);
    if (podcasts.length) parts.push(`${podcasts.length} 档播客`);
    if (videos.length) parts.push(`${videos.length} 部视频`);
    return parts.join(" · ");
  });

  function markCoverFailed(id: string) {
    if (!failedCovers[id]) {
      failedCovers = { ...failedCovers, [id]: true };
    }
  }
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-hidden bg-background">
  <div class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
    <div class="mx-auto flex min-h-full w-full max-w-6xl flex-col px-5 py-7 sm:px-8 sm:py-9 lg:px-10">
      <header class="mb-8 flex flex-wrap items-center justify-between gap-4 border-b pb-5">
        <div class="min-w-0">
          <h1 class="text-2xl font-semibold tracking-tight">资料库</h1>
          {#if summaryText}
            <p class="mt-1 text-xs tabular-nums text-muted-foreground">{summaryText}</p>
          {/if}
        </div>

        <div class="flex flex-wrap items-center gap-2">
          <Button variant="outline" size="sm" disabled={busy} onclick={onSelectReview}>
            <Layers data-icon="inline-start" aria-hidden="true" />
            <span>认知回顾</span>
            {#if inboxPointCount > 0}
              <span class="rounded-full bg-primary/10 px-1.5 py-0.5 text-[0.6875rem] font-medium leading-none tabular-nums text-primary">
                {inboxPointCount}
              </span>
            {/if}
          </Button>
          <Button size="sm" disabled={busy} onclick={onImportEpub}>
            <Plus data-icon="inline-start" aria-hidden="true" />
            导入 EPUB
          </Button>
          <Button variant="outline" size="sm" disabled={busy} onclick={onAddPodcast}>
            <Podcast data-icon="inline-start" aria-hidden="true" />
            添加播客
          </Button>
          <Button variant="outline" size="sm" disabled={busy} onclick={onAddYoutube}>
            <Video data-icon="inline-start" aria-hidden="true" />
            添加 YouTube
          </Button>
          <Button
            variant="ghost"
            size="icon-sm"
            aria-label="设置"
            title={hasGeminiKey ? "设置（Gemini 已配置）" : "设置（未配置 Gemini）"}
            onclick={onOpenSettings}
          >
            <Settings aria-hidden="true" />
          </Button>
        </div>
      </header>

      {#if !books.length && !podcasts.length && !videos.length}
        <div class="grid flex-1 place-items-center py-16 text-center">
          <div class="flex max-w-sm flex-col items-center">
            <span class="mb-4 grid size-12 place-items-center rounded-xl border bg-muted/50 text-muted-foreground">
              <BookOpenText size={22} aria-hidden="true" />
            </span>
            <h2 class="text-lg font-semibold">资料库为空</h2>
            <p class="mt-1.5 text-sm text-muted-foreground">
              导入 EPUB 电子书、小宇宙播客或 YouTube 视频。
            </p>
            <div class="mt-6 flex flex-wrap items-center justify-center gap-2.5">
              <Button size="sm" disabled={busy} onclick={onImportEpub}>
                <Plus data-icon="inline-start" aria-hidden="true" />
                导入 EPUB
              </Button>
              <Button variant="outline" size="sm" disabled={busy} onclick={onAddPodcast}>
                <Podcast data-icon="inline-start" aria-hidden="true" />
                添加播客
              </Button>
              <Button variant="outline" size="sm" disabled={busy} onclick={onAddYoutube}>
                <Video data-icon="inline-start" aria-hidden="true" />
                添加 YouTube
              </Button>
            </div>
          </div>
        </div>
      {:else}
        <div class="flex flex-col gap-10 pb-8">
          {#if books.length}
            <section aria-labelledby="shelf-books-title" class="flex flex-col gap-4">
              {#if podcasts.length || videos.length}
                <div class="flex items-baseline justify-between">
                  <h2 id="shelf-books-title" class="text-sm font-semibold text-foreground">书籍</h2>
                  <span class="text-xs tabular-nums text-muted-foreground">{books.length} 本</span>
                </div>
              {:else}
                <h2 id="shelf-books-title" class="sr-only">书籍</h2>
              {/if}

              <ul class="grid grid-cols-2 gap-x-5 gap-y-7 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-5 xl:grid-cols-6">
                {#each books as book (book.book_id)}
                  {@const hasCover = Boolean(book.cover_path && !failedCovers[book.book_id])}
                  <li>
                    <ContextMenu.Root>
                      <ContextMenu.Trigger class="block w-full">
                        <button
                          type="button"
                          disabled={busy}
                          title={book.title}
                          onclick={() => onSelectBook(book.book_id)}
                          class="group flex w-full flex-col text-left outline-none focus-visible:ring-2 focus-visible:ring-ring focus-visible:ring-offset-4 focus-visible:ring-offset-background rounded-lg disabled:pointer-events-none disabled:opacity-50"
                        >
                          <div class="relative aspect-[2/3] w-full overflow-hidden rounded-lg border border-border/80 bg-muted/50 shadow-xs transition-all duration-200 group-hover:-translate-y-1 group-hover:shadow-md">
                            {#if hasCover && book.cover_path}
                              <img
                                src={convertFileSrc(book.cover_path)}
                                alt={book.title}
                                loading="lazy"
                                class="size-full object-cover"
                                onerror={() => markCoverFailed(book.book_id)}
                              />
                              <div
                                aria-hidden="true"
                                class="pointer-events-none absolute inset-y-0 left-0 w-2 bg-gradient-to-r from-black/15 to-transparent"
                              ></div>
                            {:else}
                              <div class="relative flex size-full flex-col justify-between bg-gradient-to-br from-muted/80 via-muted/45 to-muted/90 p-4 pl-5">
                                <div
                                  aria-hidden="true"
                                  class="pointer-events-none absolute inset-y-0 left-2.5 w-px bg-border/80"
                                ></div>
                                <div class="mt-2">
                                  <p class="line-clamp-5 text-sm font-semibold leading-snug tracking-tight text-foreground wrap-anywhere">
                                    {book.title}
                                  </p>
                                </div>
                                {#if book.authors.length}
                                  <p class="line-clamp-2 text-[0.75rem] leading-snug text-muted-foreground wrap-anywhere">
                                    {book.authors.join("、")}
                                  </p>
                                {/if}
                              </div>
                            {/if}
                          </div>

                          <div class="mt-2.5 px-0.5">
                            <p class="line-clamp-2 text-sm font-medium leading-snug text-foreground wrap-anywhere">
                              {book.title}
                            </p>
                            {#if book.authors.length}
                              <p class="mt-0.5 truncate text-xs text-muted-foreground">
                                {book.authors.join("、")}
                              </p>
                            {/if}
                          </div>
                        </button>
                      </ContextMenu.Trigger>
                      <ContextMenu.Content>
                        <ContextMenu.Item
                          variant="destructive"
                          disabled={busy}
                          onSelect={() => onDeleteBook(book)}
                        >
                          <Trash2 aria-hidden="true" />
                          删除书籍
                        </ContextMenu.Item>
                      </ContextMenu.Content>
                    </ContextMenu.Root>
                  </li>
                {/each}
              </ul>
            </section>
          {/if}

          {#if podcasts.length}
            <section aria-labelledby="shelf-podcasts-title" class="flex flex-col gap-4">
              <div class="flex items-baseline justify-between">
                <h2 id="shelf-podcasts-title" class="text-sm font-semibold text-foreground">播客</h2>
                <span class="text-xs tabular-nums text-muted-foreground">{podcasts.length} 档</span>
              </div>

              <ul class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
                {#each podcasts as podcast (podcast.podcast_id)}
                  {@const hasArtwork = Boolean(podcast.cover_url && !failedCovers[podcast.podcast_id])}
                  <li>
                    <ContextMenu.Root>
                      <ContextMenu.Trigger class="block w-full">
                        <button
                          type="button"
                          disabled={busy}
                          title={podcast.title}
                          onclick={() => onSelectPodcast(podcast.podcast_id)}
                          class="group flex w-full items-center gap-3.5 rounded-xl border border-border/80 bg-card p-3 text-left transition-colors hover:bg-accent/50 focus-visible:outline-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50"
                        >
                          <div class="grid size-14 shrink-0 place-items-center overflow-hidden rounded-lg border border-border/60 bg-muted/60 text-muted-foreground">
                            {#if hasArtwork && podcast.cover_url}
                              <img
                                src={podcast.cover_url}
                                alt={podcast.title}
                                loading="lazy"
                                class="size-full object-cover"
                                onerror={() => markCoverFailed(podcast.podcast_id)}
                              />
                            {:else}
                              <Podcast size={20} aria-hidden="true" />
                            {/if}
                          </div>
                          <div class="min-w-0 flex-1">
                            <p class="line-clamp-2 text-sm font-medium leading-snug text-foreground wrap-anywhere">
                              {podcast.title}
                            </p>
                            {#if podcast.author}
                              <p class="mt-1 truncate text-xs text-muted-foreground">
                                {podcast.author}
                              </p>
                            {/if}
                          </div>
                        </button>
                      </ContextMenu.Trigger>
                      <ContextMenu.Content>
                        <ContextMenu.Item
                          variant="destructive"
                          disabled={busy}
                          onSelect={() => onDeletePodcast(podcast)}
                        >
                          <Trash2 aria-hidden="true" />
                          删除节目
                        </ContextMenu.Item>
                      </ContextMenu.Content>
                    </ContextMenu.Root>
                  </li>
                {/each}
              </ul>
            </section>
          {/if}

          {#if videos.length}
            <section aria-labelledby="shelf-videos-title" class="flex flex-col gap-4">
              <div class="flex items-baseline justify-between">
                <h2 id="shelf-videos-title" class="text-sm font-semibold">YouTube 视频</h2>
                <span class="text-xs tabular-nums text-muted-foreground">{videos.length} 部</span>
              </div>

              <ul class="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
                {#each videos as video (video.video_id)}
                  <li>
                    <ContextMenu.Root>
                      <ContextMenu.Trigger class="block w-full">
                        <button
                          type="button"
                          disabled={busy}
                          title={video.title}
                          onclick={() => onSelectYoutube(video.video_id)}
                          class="flex w-full items-center gap-3.5 rounded-xl border border-border/80 bg-card p-3 text-left transition-colors hover:bg-accent/50 focus-visible:outline-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50"
                        >
                          <div class="grid aspect-video w-24 shrink-0 place-items-center overflow-hidden rounded-lg border border-border/60 bg-muted/60 text-muted-foreground">
                            {#if !failedCovers[video.video_id]}
                              <img
                                src={`https://i.ytimg.com/vi/${video.video_id}/mqdefault.jpg`}
                                alt=""
                                loading="lazy"
                                class="size-full object-cover"
                                onerror={() => markCoverFailed(video.video_id)}
                              />
                            {:else}
                              <Video size={20} aria-hidden="true" />
                            {/if}
                          </div>
                          <div class="min-w-0 flex-1">
                            <p class="line-clamp-2 text-sm font-medium leading-snug wrap-anywhere">
                              {video.title}
                            </p>
                            <p class="mt-1 truncate text-xs text-muted-foreground">{video.channel}</p>
                          </div>
                        </button>
                      </ContextMenu.Trigger>
                      <ContextMenu.Content>
                        <ContextMenu.Item
                          variant="destructive"
                          disabled={busy}
                          onSelect={() => onDeleteYoutube(video)}
                        >
                          <Trash2 aria-hidden="true" />
                          删除视频
                        </ContextMenu.Item>
                      </ContextMenu.Content>
                    </ContextMenu.Root>
                  </li>
                {/each}
              </ul>
            </section>
          {/if}
        </div>
      {/if}
    </div>
  </div>
</div>
