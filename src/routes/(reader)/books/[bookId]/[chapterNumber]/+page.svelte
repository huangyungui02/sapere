<script lang="ts">
  import ReaderPage from "#lib/features/library/reader-page.svelte";
  import type { PageProps } from "./$types";
  let { data }: PageProps = $props();
</script>
{#key data.book.book_id}
  <ReaderPage reader={{ kind: "book", book: data.book, chapter: data.chapter }} />
{/key}
