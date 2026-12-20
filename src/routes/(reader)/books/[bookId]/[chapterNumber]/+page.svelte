<script lang="ts">
  import { getWorkspaceContext } from "#lib/workspace/workspace-context.js";
  import BookReader from "./book-reader.svelte";
  import { readerAnnotations } from "../../../reader-annotations.js";
  import type { PageProps } from "./$types";

  let { data }: PageProps = $props();
  const { workspace } = getWorkspaceContext();
  const chapter = $derived(data.book.chapters[data.chapter]);
  const annotations = $derived(readerAnnotations(workspace, { kind: "chapter", book_id: data.book.book_id, number: chapter.number }, chapter.summary));
</script>

{#key data.book.book_id}
  <BookReader book={data.book} selected={data.chapter} models={workspace.geminiModels} {annotations} />
{/key}
