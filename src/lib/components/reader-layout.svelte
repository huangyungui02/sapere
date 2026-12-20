<script lang="ts">
  import { tick, type ComponentProps, type Snippet } from "svelte";
  import { snapshot } from "$app/navigation";
  import { MediaQuery } from "svelte/reactivity";
  import ReaderPanel from "#lib/features/content-chat/reader-panel.svelte";
  import ReaderSummary from "#lib/features/content-chat/reader-summary.svelte";
  import type { ContentChatSource, GeminiModelInfo, ReaderAnnotations } from "#lib/types.js";

  let {
    title,
    hideHeading = false,
    source,
    models,
    media,
    annotations,
    scrollArea = $bindable<HTMLElement>(),
    leading,
    children,
  }: {
    title: string;
    hideHeading?: boolean;
    source?: ContentChatSource;
    models: GeminiModelInfo[];
    media?: ComponentProps<typeof ReaderPanel>["media"];
    annotations: ReaderAnnotations;
    scrollArea?: HTMLElement;
    leading?: Snippet;
    children: Snippet;
  } = $props();

  const desktop = new MediaQuery("(min-width: 64rem)", true);
  let desktopExpanded = $state(true);
  let mobileExpanded = $state(false);
  let mobileReaderScroll = 0;
  const expanded = $derived(desktop.current ? desktopExpanded : mobileExpanded);
  const showingMobilePanel = $derived(Boolean(source && !desktop.current && expanded));
  const sourceKey = $derived(
    source?.kind === "chapter" ? `${source.book_id}:${source.number}`
      : source?.kind === "podcast" ? source.episode_id : source?.video_id,
  );

  $effect.pre(() => {
    void sourceKey;
    mobileExpanded = false;
    mobileReaderScroll = 0;
  });

  snapshot({
    id: "reader-layout",
    capture: () => ({ desktopExpanded, mobileExpanded, scroll: showingMobilePanel ? mobileReaderScroll : scrollArea?.scrollTop ?? 0 }),
    restore: (value) => {
      desktopExpanded = value.desktopExpanded;
      mobileExpanded = value.mobileExpanded;
      mobileReaderScroll = value.scroll;
      if (!showingMobilePanel) void tick().then(() => scrollArea?.scrollTo(0, value.scroll));
    },
  });

  function togglePanel() {
    if (desktop.current) {
      desktopExpanded = !desktopExpanded;
    } else if (mobileExpanded) {
      mobileExpanded = false;
      void tick().then(() => scrollArea?.scrollTo(0, mobileReaderScroll));
    } else {
      mobileReaderScroll = scrollArea?.scrollTop ?? 0;
      mobileExpanded = true;
    }
  }
</script>

<div class={[
  "flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden lg:grid lg:grid-rows-[minmax(0,1fr)]",
  source && expanded
    ? "lg:grid-cols-[minmax(0,13fr)_minmax(0,7fr)]"
    : source ? "lg:grid-cols-[minmax(0,1fr)_3rem]" : "lg:grid-cols-1",
]}>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (The independent reader must be keyboard-scrollable.) -->
  <section
    bind:this={scrollArea}
    aria-labelledby="reader-title"
    tabindex="0"
    class={[
      "min-h-0 min-w-0 flex-1 overflow-y-auto overscroll-contain outline-none [overflow-anchor:none] focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring",
      showingMobilePanel && "hidden",
    ]}
  >
    <div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-5 pt-7 pb-12 sm:px-8 sm:pt-9">
      <h1
        id="reader-title"
        class={hideHeading ? "sr-only" : "text-2xl font-semibold tracking-tight wrap-anywhere sm:text-3xl"}
      >
        {title}
      </h1>
      {@render leading?.()}
      {#if source}
        {#key sourceKey}
          <ReaderSummary {annotations} canGenerate={!media || Boolean(media.segments?.length)} />
        {/key}
      {/if}
      {@render children()}
    </div>
  </section>

  {#if source}
    <ReaderPanel {source} {sourceKey} {models} {media} {annotations} {expanded} onToggle={togglePanel} />
  {/if}
</div>
