<script lang="ts">
  import LibraryHome from "#lib/features/library/library-home.svelte";
  import { getWorkspaceContext } from "#lib/features/library/workspace-context.js";
  import { goto } from "$app/navigation";
  const { workspace, triggerImportEpub, openLinkDialog, requestDelete } = getWorkspaceContext();
</script>

<LibraryHome
  books={workspace.books}
  podcasts={workspace.podcasts}
  videos={workspace.videos}
  busy={workspace.busy}
  onImportEpub={triggerImportEpub}
  onAddPodcast={() => openLinkDialog("podcast")}
  onAddYoutube={() => openLinkDialog("youtube")}
  onSelectBook={(bookId) => void goto(`/books/${encodeURIComponent(bookId)}`)}
  onSelectPodcast={(podcastId) => void workspace.loadPodcast({ podcastId })}
  onSelectYoutube={(videoId) => void workspace.loadYoutube({ videoId })}
  onDeleteBook={(book) => requestDelete({ kind: "book", id: book.book_id, title: book.title })}
  onDeletePodcast={(show) =>
    requestDelete({ kind: "podcast", id: show.podcast_id, title: show.title })}
/>
