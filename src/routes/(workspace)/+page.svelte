<script lang="ts">
  import { goto } from "$app/navigation";
  import { getWorkspaceContext } from "#lib/workspace/workspace-context.js";
  import AddLinkDialog from "./add-link-dialog.svelte";
  import { convertFileSrc, invoke, isTauri } from "@tauri-apps/api/core";
  import { BookOpen, Plus, Podcast, Trash2, Video } from "@lucide/svelte";
  import EmptyState from "#lib/components/empty-state.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import * as ContextMenu from "#lib/components/ui/context-menu/index.js";
  import type { BookPreview, PodcastItem, YoutubeVideo } from "#lib/types.js";

  const { workspace, requestDelete } = getWorkspaceContext();
  const books = $derived(workspace.books);
  const podcasts = $derived(workspace.podcasts);
  const videos = $derived(workspace.videos);
  const busy = $derived(workspace.busy);
  let linkDialogOpen = $state(false);
  let linkSource = $state<"podcast" | "youtube">("podcast");
  let epubPicker: HTMLInputElement;

  function openLinkDialog(source: "podcast" | "youtube") {
    linkSource = source;
    linkDialogOpen = true;
  }

  function onImportEpub() {
    if (!busy) epubPicker.click();
  }

  async function chooseEpub(event: Event) {
    const picker = event.currentTarget as HTMLInputElement;
    const file = picker.files?.[0];
    picker.value = "";
    if (!file || busy) return;
    if (!/\.epub$/i.test(file.name) || file.size === 0 || file.size > 64 * 1024 * 1024) {
      workspace.reportError("请选择不超过 64 MB 的 EPUB 文件。");
      return;
    }
    if (!isTauri()) {
      workspace.reportError("请在 Sapere 桌面应用中打开 EPUB。");
      return;
    }
    let bookId = "";
    if (await workspace.run({ kind: "import-book", message: "正在导入 EPUB" }, async () => {
      const book = await invoke<BookPreview>("import_epub", await file.arrayBuffer(), {
        headers: { "x-epub-filename": encodeURIComponent(file.name) },
      });
      bookId = book.book_id;
      await workspace.refreshBooks();
    })) await onSelectBook(bookId);
  }

  function onSelectBook(bookId: string) {
    return goto(`/books/${encodeURIComponent(bookId)}`);
  }

  function onSelectYoutube(videoId: string) {
    if (!isTauri()) {
      workspace.reportError("请在 Sapere 桌面应用中添加 YouTube 视频。");
      return;
    }
    return goto(`/videos/${encodeURIComponent(videoId)}`);
  }

  async function openPodcast(source: { url: string } | { podcastId: string }) {
    if (!isTauri()) {
      workspace.reportError("请在 Sapere 桌面应用中添加播客。");
      return false;
    }
    const importing = "url" in source;
    let episodeId = "";
    const opened = await workspace.run({ kind: importing ? "import-podcast" : "open-podcast", message: importing ? "正在读取小宇宙单集" : "正在打开播客" }, async () => {
      const episode = await invoke<PodcastItem>(importing ? "import_podcast" : "open_podcast", source);
      episodeId = episode.episode_id;
      if (importing) await workspace.refreshPodcasts();
    }, !importing);
    if (opened) await goto(`/podcasts/${encodeURIComponent(episodeId)}`);
    return opened;
  }

  async function importYoutube(url: string) {
    if (!isTauri()) {
      workspace.reportError("请在 Sapere 桌面应用中添加 YouTube 视频。");
      return false;
    }
    let videoId = "";
    const imported = await workspace.run({ kind: "import-video", message: "正在读取 YouTube 视频" }, async () => {
      const video = await invoke<YoutubeVideo>("import_youtube_video", { url });
      videoId = video.video_id;
      await workspace.refreshVideos();
    });
    if (imported) await onSelectYoutube(videoId);
    return imported;
  }

  let failedCovers = $state<Record<string, true>>({});

  const youtubeChannels = $derived.by(() => {
    const channels = new Map<string, {
      id: string;
      name: string;
      avatarUrl: string | null;
      firstVideoId: string;
      count: number;
    }>();
    for (const video of videos) {
      const channel = channels.get(video.channel_id);
      if (channel) {
        channel.count += 1;
      } else {
        channels.set(video.channel_id, {
          id: video.channel_id,
          name: video.channel,
          avatarUrl: video.channel_avatar_url,
          firstVideoId: video.video_id,
          count: 1,
        });
      }
    }
    return [...channels.values()].sort((left, right) => left.name.localeCompare(right.name));
  });

  function markCoverFailed(id: string) {
    if (!failedCovers[id]) {
      failedCovers = { ...failedCovers, [id]: true };
    }
  }
</script>

<input bind:this={epubPicker} type="file" accept=".epub,application/epub+zip" hidden disabled={busy} onchange={chooseEpub} />
<AddLinkDialog bind:open={linkDialogOpen} source={linkSource} {busy}
  onSubmit={(url) => linkSource === "youtube" ? importYoutube(url) : openPodcast({ url })} />

{#snippet sectionHeader(id: string, title: string, count: string, action: string, onclick: () => void, hasItems: boolean, importing = false)}
  <div class="flex flex-wrap items-center justify-between gap-3">
    <div class="flex items-center gap-2">
      <h2 {id} class="text-xl font-semibold tracking-tight">{title}</h2>
      {#if hasItems}
        <Button
          variant="secondary"
          size="icon-xs"
          class="rounded-full"
          aria-label={action}
          title={action}
          disabled={busy}
          {onclick}
        >
          {#if importing}<Spinner aria-label="正在导入" />{:else}<Plus aria-hidden="true" />{/if}
        </Button>
        {#if importing}<span role="status" class="text-xs text-muted-foreground">正在导入</span>{/if}
      {/if}
    </div>
    <span class="text-xs tabular-nums text-muted-foreground">{count}</span>
  </div>
{/snippet}

<div class="flex min-h-0 flex-1 flex-col overflow-hidden bg-background">
  <div class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
    <div class="@container mx-auto flex min-h-full w-full max-w-6xl flex-col px-5 py-7 sm:px-8 sm:py-9 lg:px-10">
      <header class="mb-8 flex flex-wrap items-center justify-between gap-4 border-b pb-5">
        <h1 class="text-2xl font-semibold tracking-tight">资料库</h1>
        {#if workspace.pending?.kind === "load-library"}
          <span role="status" class="flex items-center gap-2 text-sm text-muted-foreground"><Spinner /> 正在打开资料库</span>
        {/if}
      </header>

      <div class="flex flex-col gap-8 pb-8">
        <section aria-labelledby="shelf-books-title" class="flex flex-col gap-4">
          {@render sectionHeader("shelf-books-title", "书籍", `${books.length} 本`, "导入 EPUB", onImportEpub, Boolean(books.length), workspace.pending?.kind === "import-book")}
          {#if books.length}
            <ul class="grid grid-cols-2 gap-x-5 gap-y-7 @sm:grid-cols-3 @lg:grid-cols-4 @2xl:grid-cols-5 @4xl:grid-cols-6">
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
                        onSelect={() => requestDelete({ kind: "book", id: book.book_id, title: book.title })}
                      >
                        <Trash2 aria-hidden="true" />
                        删除书籍
                      </ContextMenu.Item>
                    </ContextMenu.Content>
                  </ContextMenu.Root>
                </li>
              {/each}
            </ul>
          {:else if workspace.pending?.kind !== "load-library"}
            <EmptyState icon={BookOpen} title="还没有书籍" description="导入 EPUB 电子书，开始阅读。" class="min-h-48 border p-4">
              <Button variant="outline" size="sm" disabled={busy} onclick={onImportEpub}>
                {#if workspace.pending?.kind === "import-book"}<Spinner data-icon="inline-start" /> 正在导入{:else}<Plus data-icon="inline-start" aria-hidden="true" /> 导入 EPUB{/if}
              </Button>
            </EmptyState>
          {/if}
        </section>

        <section aria-labelledby="shelf-podcasts-title" class="flex flex-col gap-4">
          {@render sectionHeader("shelf-podcasts-title", "播客", `${podcasts.length} 档`, "添加播客", () => openLinkDialog("podcast"), Boolean(podcasts.length))}
          {#if podcasts.length}
            <ul class="grid grid-cols-1 gap-3 @lg:grid-cols-2 @3xl:grid-cols-3">
              {#each podcasts as podcast (podcast.podcast_id)}
                {@const hasArtwork = Boolean(podcast.cover_url && !failedCovers[podcast.podcast_id])}
                <li>
                  <ContextMenu.Root>
                    <ContextMenu.Trigger class="block w-full">
                      <button
                        type="button"
                        disabled={busy}
                        title={podcast.title}
                        onclick={() => openPodcast({ podcastId: podcast.podcast_id })}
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
                        onSelect={() => requestDelete({ kind: "podcast", id: podcast.podcast_id, title: podcast.title })}
                      >
                        <Trash2 aria-hidden="true" />
                        删除节目
                      </ContextMenu.Item>
                    </ContextMenu.Content>
                  </ContextMenu.Root>
                </li>
              {/each}
            </ul>
          {:else if workspace.pending?.kind !== "load-library"}
            <EmptyState icon={Podcast} title="还没有播客" description="添加小宇宙播客单集链接。" class="min-h-48 border p-4">
              <Button variant="outline" size="sm" disabled={busy} onclick={() => openLinkDialog("podcast")}>
                <Plus data-icon="inline-start" aria-hidden="true" /> 添加播客
              </Button>
            </EmptyState>
          {/if}
        </section>

        <section aria-labelledby="shelf-videos-title" class="flex flex-col gap-4">
          {@render sectionHeader("shelf-videos-title", "视频", `${videos.length} 部`, "添加视频", () => openLinkDialog("youtube"), Boolean(videos.length))}
          {#if videos.length}
            <ul class="grid grid-cols-1 gap-3 @lg:grid-cols-2 @3xl:grid-cols-3">
              {#each youtubeChannels as channel (channel.id)}
                <li>
                  <button
                    type="button"
                    disabled={busy}
                    title={channel.name}
                    onclick={() => onSelectYoutube(channel.firstVideoId)}
                    class="flex w-full items-center gap-3.5 rounded-xl border border-border/80 bg-card p-3 text-left transition-colors hover:bg-accent/50 focus-visible:outline-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50"
                  >
                    <div class="grid size-14 shrink-0 place-items-center overflow-hidden rounded-lg border border-border/60 bg-muted/60 text-muted-foreground">
                      {#if channel.avatarUrl && !failedCovers[channel.avatarUrl]}
                        <img
                          src={channel.avatarUrl}
                          alt=""
                          loading="lazy"
                          class="size-full object-cover"
                          onerror={() => channel.avatarUrl && markCoverFailed(channel.avatarUrl)}
                        />
                      {:else}
                        <Video size={20} aria-hidden="true" />
                      {/if}
                    </div>
                    <div class="min-w-0 flex-1">
                      <p class="line-clamp-2 text-sm font-medium leading-snug wrap-anywhere">{channel.name}</p>
                      <p class="mt-1 text-xs text-muted-foreground">{channel.count} 部视频</p>
                    </div>
                  </button>
                </li>
              {/each}
            </ul>
          {:else if workspace.pending?.kind !== "load-library"}
            <EmptyState icon={Video} title="还没有视频" description="添加 YouTube 视频链接。" class="min-h-48 border p-4">
              <Button variant="outline" size="sm" disabled={busy} onclick={() => openLinkDialog("youtube")}>
                <Plus data-icon="inline-start" aria-hidden="true" /> 添加视频
              </Button>
            </EmptyState>
          {/if}
        </section>
      </div>
    </div>
  </div>
</div>
