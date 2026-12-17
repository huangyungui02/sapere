<script lang="ts">
  import { onMount } from "svelte";
  import AddLinkDialog from "#lib/components/add-link-dialog.svelte";
  import DeleteConfirmDialog, {
    type DeleteTarget,
  } from "#lib/components/delete-confirm-dialog.svelte";
  import MobileReaderBar from "#lib/components/mobile-reader-bar.svelte";
  import ReaderSidebar from "#lib/components/reader-sidebar.svelte";
  import StatusToast from "#lib/components/status-toast.svelte";
  import BookReader from "#lib/features/book/book-reader.svelte";
  import LibraryHome from "#lib/features/library/library-home.svelte";
  import { LibraryWorkspace } from "#lib/features/library/workspace.svelte.js";
  import PodcastEpisode from "#lib/features/podcast/podcast-episode.svelte";
  import PointReview from "#lib/features/point-review/point-review.svelte";
  import SettingsDialog from "#lib/features/settings/settings-dialog.svelte";
  import YoutubeVideoDetail from "#lib/features/youtube/youtube-video.svelte";
  import type { PointRetention, YoutubeVideo } from "#lib/types.js";

  const workspace = new LibraryWorkspace();

  let pointMergeOpen = $state(false);
  let linkDialogOpen = $state(false);
  let linkSource = $state<"podcast" | "youtube">("podcast");
  let settingsDialogOpen = $state(false);
  let deleteTarget = $state<DeleteTarget | null>(null);
  let epubPicker: HTMLInputElement;

  onMount(() => {
    workspace.init();
  });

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

  function requestVideoDelete(video: YoutubeVideo) {
    deleteTarget = { kind: "youtube", id: video.video_id, title: video.title };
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
        book={workspace.preview}
        podcast={workspace.podcast}
        video={workspace.video}
        channelVideos={workspace.channelVideos}
        selectedChapter={workspace.selectedChapter}
        reviewActive={workspace.reviewMode}
        inboxPointCount={workspace.inboxPointCount}
        settings={workspace.settings}
        busy={workspace.busy}
        inert={pointMergeOpen}
        onGoHome={() => workspace.goHome()}
        onSelectReview={() => workspace.openReview()}
        onSelectChapter={(index) => workspace.selectChapter(index)}
        onSelectEpisode={(episodeId) => void workspace.loadPodcast({ episodeId })}
        onDeleteEpisode={(episode) =>
          (deleteTarget = { kind: "episode", id: episode.episode_id, title: episode.title })}
        onSelectVideo={(videoId) => void workspace.loadYoutube({ videoId })}
        onDeleteVideo={requestVideoDelete}
        onOpenSettings={() => (settingsDialogOpen = true)}
      />

      <div class="flex min-h-0 min-w-0 flex-col overflow-hidden">
        <MobileReaderBar
          book={workspace.preview}
          podcast={workspace.podcast}
          video={workspace.video}
          channelVideos={workspace.channelVideos}
          selectedChapter={workspace.selectedChapter}
          reviewMode={workspace.reviewMode}
          inboxPointCount={workspace.inboxPointCount}
          busy={workspace.busy}
          inert={pointMergeOpen}
          onGoHome={() => workspace.goHome()}
          onSelectChapter={(index) => workspace.selectChapter(index)}
          onSelectEpisode={(episodeId) => void workspace.loadPodcast({ episodeId })}
          onSelectVideo={(videoId) => void workspace.loadYoutube({ videoId })}
          onSelectReview={() => workspace.openReview()}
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
              onDelete={requestVideoDelete}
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
  settings={workspace.settings}
  busy={workspace.busy}
  onSave={(apiKey) => workspace.saveApiKey(apiKey)}
  onClear={() => workspace.clearApiKey()}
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
