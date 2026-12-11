<script lang="ts">
  import { BookOpen, Layers, LibraryBig, Podcast, Settings, Trash2 } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as ContextMenu from "#lib/components/ui/context-menu/index.js";
  import type { Book, PodcastItem, SettingsView } from "#lib/types.js";

  let {
    books,
    podcasts,
    activeBookId,
    activePodcastId,
    reviewActive,
    inboxPointCount,
    settings,
    busy,
    onSelectReview,
    onSelectBook,
    onSelectPodcast,
    onDeleteBook,
    onDeletePodcast,
    onOpenSettings,
  }: {
    books: Book[];
    podcasts: PodcastItem[];
    activeBookId: string | null;
    activePodcastId: string | null;
    reviewActive: boolean;
    inboxPointCount: number;
    settings: SettingsView | null;
    busy: boolean;
    onSelectReview: () => void;
    onSelectBook: (bookId: string) => void;
    onSelectPodcast: (episodeId: string) => void;
    onDeleteBook: (book: Book) => void;
    onDeletePodcast: (episode: PodcastItem) => void;
    onOpenSettings: () => void;
  } = $props();

  const hasGeminiKey = $derived(
    Boolean(settings?.has_saved_gemini_api_key || settings?.has_env_gemini_api_key),
  );
</script>

<aside
  class="hidden min-h-0 min-w-0 flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground md:flex"
  aria-labelledby="library-title"
>
  <div class="shrink-0 border-b border-sidebar-border px-2.5 py-2.5">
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

  <div class="flex h-12 shrink-0 items-center justify-between px-4">
    <h2 id="library-title" class="flex items-center gap-2 text-sm font-semibold">
      <LibraryBig size={15} aria-hidden="true" class="text-muted-foreground" />
      书库
    </h2>
    {#if books.length || podcasts.length}
      <span class="text-xs tabular-nums text-muted-foreground">
        {books.length + podcasts.length} 项
      </span>
    {/if}
  </div>

  <nav class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-2.5 pb-3" aria-label="书库">
    {#if books.length}
      <ul class="flex flex-col gap-1">
        {#each books as book (book.book_id)}
          <li>
            <ContextMenu.Root>
              <ContextMenu.Trigger class="block w-full">
                <Button
                  variant={activeBookId === book.book_id ? "secondary" : "ghost"}
                  class="h-auto w-full items-start justify-start gap-2.5 py-2.5 text-left whitespace-normal"
                  aria-current={activeBookId === book.book_id ? "true" : undefined}
                  title={book.title}
                  disabled={busy}
                  onclick={() => onSelectBook(book.book_id)}
                >
                  <BookOpen class="mt-0.5 text-muted-foreground" data-icon="inline-start" aria-hidden="true" />
                  <span class="min-w-0 flex-1">
                    <span class="line-clamp-2 wrap-anywhere">{book.title}</span>
                    {#if book.authors.length}
                      <span class="mt-0.5 block truncate text-xs font-normal text-muted-foreground">{book.authors.join("、")}</span>
                    {/if}
                  </span>
                </Button>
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
    {/if}

    {#if podcasts.length}
      <h3 class="px-2.5 pt-3 pb-1.5 text-xs font-medium text-muted-foreground">播客</h3>
      <ul class="flex flex-col gap-1">
        {#each podcasts as episode (episode.episode_id)}
          <li>
            <ContextMenu.Root>
              <ContextMenu.Trigger class="block w-full">
                <Button
                  variant={activePodcastId === episode.episode_id ? "secondary" : "ghost"}
                  class="h-auto w-full items-start justify-start gap-2.5 py-2.5 text-left whitespace-normal"
                  aria-current={activePodcastId === episode.episode_id ? "true" : undefined}
                  title={episode.title}
                  disabled={busy}
                  onclick={() => onSelectPodcast(episode.episode_id)}
                >
                  <Podcast class="mt-0.5 text-muted-foreground" data-icon="inline-start" aria-hidden="true" />
                  <span class="min-w-0 flex-1">
                    <span class="line-clamp-2 wrap-anywhere">{episode.title}</span>
                    {#if episode.author || episode.show_title}
                      <span class="mt-0.5 block truncate text-xs font-normal text-muted-foreground">
                        {episode.author || episode.show_title}
                      </span>
                    {/if}
                  </span>
                </Button>
              </ContextMenu.Trigger>
              <ContextMenu.Content>
                <ContextMenu.Item
                  variant="destructive"
                  disabled={busy}
                  onSelect={() => onDeletePodcast(episode)}
                >
                  <Trash2 aria-hidden="true" />
                  删除播客
                </ContextMenu.Item>
              </ContextMenu.Content>
            </ContextMenu.Root>
          </li>
        {/each}
      </ul>
    {/if}
  </nav>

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
