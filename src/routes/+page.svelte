<script lang="ts">
  import { convertFileSrc } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import AddLinkDialog from "#lib/components/add-link-dialog.svelte";
  import DeleteConfirmDialog, {
    type DeleteTarget,
  } from "#lib/components/delete-confirm-dialog.svelte";
  import MobileReaderBar from "#lib/components/mobile-reader-bar.svelte";
  import type { ReaderNavigation } from "#lib/components/reader-navigation.js";
  import ReaderSidebar from "#lib/components/reader-sidebar.svelte";
  import StatusToast from "#lib/components/status-toast.svelte";
  import BookReader from "#lib/features/book/book-reader.svelte";
  import LibraryHome from "#lib/features/library/library-home.svelte";
  import { LibraryWorkspace } from "#lib/features/library/workspace.svelte.js";
  import PodcastEpisode from "#lib/features/podcast/podcast-episode.svelte";
  import PointReview from "#lib/features/point-review/point-review.svelte";
  import SettingsDialog from "#lib/features/settings/settings-dialog.svelte";
  import YoutubeVideoDetail from "#lib/features/youtube/youtube-video.svelte";
  import type { PointRetention } from "#lib/types.js";

  const workspace = new LibraryWorkspace();
  const themeStorageKey = "sapere-theme";

  let pointMergeOpen = $state(false);
  let linkDialogOpen = $state(false);
  let linkSource = $state<"podcast" | "youtube">("podcast");
  let settingsDialogOpen = $state(false);
  let theme = $state("light");
  let systemDark = $state(false);
  let deleteTarget = $state<DeleteTarget | null>(null);
  let epubPicker: HTMLInputElement;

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
        activeId: workspace.selectedChapter === null ? "overview" : String(workspace.selectedChapter),
        items: [
          { id: "overview", title: "全书概览", overview: true, select: () => workspace.selectChapter(null) },
          ...preview.chapters.map((chapter, index) => ({
            id: String(index),
            title: chapter.title,
            select: () => workspace.selectChapter(index),
          })),
        ],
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
            request: () => (deleteTarget = { kind: "episode", id: episode.episode_id, title: episode.title }),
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
            request: () => (deleteTarget = { kind: "youtube", id: item.video_id, title: item.title }),
          },
        })),
      };
    }

    return null;
  });

  onMount(() => {
    workspace.init();
    try {
      const savedTheme = localStorage.getItem(themeStorageKey);
      if (savedTheme === "light" || savedTheme === "dark" || savedTheme === "system") {
        theme = savedTheme;
      }
    } catch {
      // The theme can still be changed for this session.
    }

    const colorScheme = window.matchMedia("(prefers-color-scheme: dark)");
    systemDark = colorScheme.matches;
    const updateSystemTheme = (event: MediaQueryListEvent) => {
      systemDark = event.matches;
    };
    colorScheme.addEventListener("change", updateSystemTheme);
    return () => colorScheme.removeEventListener("change", updateSystemTheme);
  });

  $effect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && systemDark));
  });

  function changeTheme(nextTheme: string) {
    theme = nextTheme;
    try {
      localStorage.setItem(themeStorageKey, nextTheme);
    } catch {
      // Keep the selected theme active for this session.
    }
  }

  function openLinkDialog(source: "podcast" | "youtube") {
    linkSource = source;
    linkDialogOpen = true;
  }

  function triggerImportEpub() {
    if (!workspace.busy) epubPicker.click();
  }

  async function chooseEpub(event: Event) {
    const picker = event.currentTarget as HTMLInputElement;
    const file = picker.files?.[0];
    picker.value = "";
    if (!file) return;
    await workspace.importEpub(file);
  }

  async function confirmDelete(target: DeleteTarget, pointRetention: PointRetention) {
    if (workspace.busy) return;
    deleteTarget = null;
    await workspace.confirmDeleteTarget(target, pointRetention);
  }

  function handleWindowContextMenu(event: MouseEvent) {
    if (event.defaultPrevented) return;
    const target = event.target;
    if (
      target instanceof HTMLInputElement ||
      target instanceof HTMLTextAreaElement ||
      (target instanceof HTMLElement && target.isContentEditable)
    ) {
      return;
    }
    if (window.getSelection()?.toString().trim()) return;
    event.preventDefault();
  }
</script>

<svelte:head>
  <title>Sapere</title>
</svelte:head>

<svelte:window oncontextmenu={handleWindowContextMenu} />

<main class="flex h-dvh min-w-0 flex-col overflow-hidden bg-background">
  <input
    bind:this={epubPicker}
    type="file"
    accept=".epub,application/epub+zip"
    hidden
    disabled={workspace.busy}
    onchange={chooseEpub}
  />

  {#if !workspace.inDetailView}
    <LibraryHome
      books={workspace.books}
      podcasts={workspace.podcasts}
      videos={workspace.videos}
      inboxPointCount={workspace.inboxPointCount}
      settings={workspace.settings}
      busy={workspace.busy}
      onImportEpub={triggerImportEpub}
      onAddPodcast={() => openLinkDialog("podcast")}
      onAddYoutube={() => openLinkDialog("youtube")}
      onOpenSettings={() => (settingsDialogOpen = true)}
      onSelectReview={() => workspace.openReview()}
      onSelectBook={(bookId) => void workspace.openBook(bookId)}
      onSelectPodcast={(podcastId) => void workspace.loadPodcast({ podcastId })}
      onSelectYoutube={(videoId) => void workspace.loadYoutube({ videoId })}
      onDeleteBook={(book) => (deleteTarget = { kind: "book", id: book.book_id, title: book.title })}
      onDeletePodcast={(show) =>
        (deleteTarget = { kind: "podcast", id: show.podcast_id, title: show.title })}
    />
  {:else}
    <div
      class="grid min-h-0 flex-1 grid-rows-[minmax(0,1fr)] md:grid-cols-[15rem_minmax(0,1fr)] xl:grid-cols-[16rem_minmax(0,1fr)]"
    >
      <ReaderSidebar
        {navigation}
        reviewActive={workspace.reviewMode}
        settings={workspace.settings}
        busy={workspace.busy}
        inert={pointMergeOpen}
        onGoHome={() => workspace.goHome()}
        onOpenSettings={() => (settingsDialogOpen = true)}
      />

      <div class="flex min-h-0 min-w-0 flex-col overflow-hidden">
        <MobileReaderBar
          {navigation}
          reviewMode={workspace.reviewMode}
          busy={workspace.busy}
          inert={pointMergeOpen}
          onGoHome={() => workspace.goHome()}
          onOpenSettings={() => (settingsDialogOpen = true)}
        />

        {#if workspace.reviewMode}
          <PointReview
            points={workspace.points}
            models={workspace.geminiModels}
            busy={workspace.busy}
            onPointUpdated={(point) => workspace.handlePointUpdated(point)}
            onPointsChanged={(changes) => workspace.handlePointsChanged(changes)}
            onError={(message) => (workspace.notice = message)}
            onMergeOpenChange={(open) => (pointMergeOpen = open)}
          />
        {:else if workspace.preview}
          {#key workspace.preview.book_id}
            <BookReader
              book={workspace.preview}
              models={workspace.geminiModels}
              bind:selected={workspace.selectedChapter}
              busy={workspace.busy}
              onAnalyze={(book) => void workspace.analyzeChapters(book)}
            />
          {/key}
        {:else if workspace.video}
          {#key workspace.video.video_id}
            <YoutubeVideoDetail
              video={workspace.video}
              models={workspace.geminiModels}
              busy={workspace.busy}
              onPlay={(videoId) => workspace.loadYoutubePlayer(videoId)}
              onExtractTranscript={(videoId) => workspace.extractYoutubeTranscript(videoId)}
            />
          {/key}
        {:else if workspace.podcast}
          {#key workspace.podcast.episode_id}
            <PodcastEpisode
              episode={workspace.podcast}
              models={workspace.geminiModels}
              loading={workspace.busy}
              onExtract={() => workspace.podcast && void workspace.extractPodcast(workspace.podcast)}
              onExtractTranscript={() => workspace.podcast && void workspace.extractPodcast(workspace.podcast, true)}
            />
          {/key}
        {/if}
      </div>
    </div>
  {/if}
</main>

<AddLinkDialog
  bind:open={linkDialogOpen}
  source={linkSource}
  busy={workspace.busy}
  onSubmit={(url) =>
    linkSource === "youtube" ? workspace.loadYoutube({ url }) : workspace.loadPodcast({ url })}
/>

<SettingsDialog
  bind:open={settingsDialogOpen}
  {theme}
  onThemeChange={changeTheme}
  settings={workspace.settings}
  busy={workspace.busy}
  onSave={(apiKey) => workspace.saveApiKey(apiKey)}
  onClear={() => workspace.saveApiKey("")}
/>

<DeleteConfirmDialog
  bind:target={deleteTarget}
  busy={workspace.busy}
  onConfirm={(target, pointRetention) => void confirmDelete(target, pointRetention)}
/>

<StatusToast
  pending={workspace.pending}
  notice={workspace.notice}
  onDismissNotice={() => (workspace.notice = "")}
/>
