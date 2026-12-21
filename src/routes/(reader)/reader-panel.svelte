<script lang="ts">
  import { FileText, GalleryVerticalEnd, Sparkles } from "@lucide/svelte";
  import { Tabs } from "bits-ui";
  import { tick, untrack } from "svelte";
  import { snapshot } from "$app/navigation";
  import TranscriptPane from "./transcript-pane.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import EmptyState from "#lib/components/empty-state.svelte";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import type { ContentChatSource, GeminiModelInfo, TranscriptSegment } from "#lib/types.js";
  import type { ReaderAnnotations, PointFilter } from "./reader-annotations.js";
  import ContentChat from "./content-chat.svelte";
  import ReaderCards from "./reader-cards.svelte";
  import ReaderPanelToggle from "./reader-panel-toggle.svelte";

  let { expanded, source, sourceKey, models, media, annotations, onToggle }: {
    expanded: boolean;
    source: ContentChatSource;
    sourceKey: string | undefined;
    models: GeminiModelInfo[];
    media?: {
      segments: TranscriptSegment[] | null;
      busy: boolean;
      progress: string | null;
      onExtract: () => void;
      onSeek?: (seconds: number) => void;
    };
    annotations: ReaderAnnotations;
    onToggle: () => void;
  } = $props();

  const panelId = "reader-panel-content";
  const label = $derived(media ? "文字稿、知识卡片与 AI 对话" : "知识卡片与 AI 对话");
  const hasTranscript = $derived(Boolean(media?.segments?.length));
  const pointsLoading = $derived(annotations.pending !== null && ["extract-points", "add-point", "set-points-status", "delete-points"].includes(annotations.pending.kind));
  const tabs = $derived([
    ...(media ? [{ value: "transcript", label: "文字稿", icon: FileText, disabled: false, loading: Boolean(media.progress) }] : []),
    { value: "points", label: "知识卡片", icon: GalleryVerticalEnd, disabled: false, loading: pointsLoading },
    { value: "chat", label: "AI 对话", icon: Sparkles, disabled: Boolean(media && !hasTranscript), loading: false },
  ]);
  let tab = $state(untrack(() => media ? "transcript" : "points"));
  let chatOpened = $state(false);
  let filter = $state<PointFilter>("all");
  let pointsViewport = $state<HTMLElement | null>(null);
  $effect.pre(() => {
    void sourceKey;
    filter = "all";
  });
  snapshot({
    id: "reader-panel",
    capture: () => ({ tab, filter, scroll: pointsViewport?.scrollTop ?? 0 }),
    restore: (value) => {
      selectTab(value.tab);
      filter = value.filter;
      void tick().then(() => pointsViewport?.scrollTo(0, value.scroll));
    },
  });

  function selectTab(value: string) {
    tab = value;
    if (value === "chat") chatOpened = true;
  }

  async function openTab(value: string) {
    selectTab(value);
    onToggle();
    await tick();
    document.getElementById(`${panelId}-${value}-tab`)?.focus();
  }

  const triggerClass = "inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md px-2 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring focus-visible:-outline-offset-2 disabled:opacity-50 data-[state=active]:bg-muted data-[state=active]:text-foreground";
</script>

<aside
  aria-label={label}
  class={[
    "order-first flex min-h-0 min-w-0 flex-col bg-muted/20 lg:order-none lg:border-l",
    expanded ? "flex-1" : "shrink-0",
  ]}
>
  <Tabs.Root value={tab} onValueChange={selectTab} class="flex min-h-0 flex-1 flex-col">
    <div class={[
      "flex h-14 shrink-0 items-center gap-2 border-b bg-background/80 px-3",
      !expanded && "lg:h-auto lg:flex-col lg:gap-0 lg:border-b-0 lg:px-0",
    ]}>
      {#if expanded}
        <Tabs.List aria-label="右侧栏内容" class="mr-auto flex min-w-0 items-center gap-1 overflow-x-auto">
          {#each tabs as item (item.value)}
            <Tabs.Trigger id={`${panelId}-${item.value}-tab`} value={item.value} disabled={item.disabled} class={triggerClass}>
              {#if item.loading && tab !== item.value}<Spinner class="shrink-0" aria-label="处理中" />{:else}<item.icon size={16} class="shrink-0" aria-hidden="true" />{/if}
              {item.label}
              {#if item.value === "points"}
                <span class="text-xs tabular-nums text-muted-foreground">{annotations.points.length}</span>
              {/if}
            </Tabs.Trigger>
          {/each}
        </Tabs.List>
      {:else}
        <div role="group" aria-label="右侧栏快捷入口" class="mr-auto flex min-w-0 items-center gap-1 lg:mr-0 lg:w-full lg:flex-col lg:py-2">
          {#each tabs as item (item.value)}
            {@const itemLabel = item.value === "points" ? `${item.label} (${annotations.points.length})` : item.label}
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={`打开${itemLabel}`}
              title={itemLabel}
              aria-controls={panelId}
              disabled={item.disabled}
              onclick={() => openTab(item.value)}
            >
              {#if item.loading}<Spinner aria-label="处理中" />{:else}<item.icon aria-hidden="true" />{/if}
            </Button>
          {/each}
        </div>
      {/if}
      <div class={["flex shrink-0 items-center justify-center", !expanded && "lg:order-first lg:h-14 lg:w-full lg:border-b"]}>
        <ReaderPanelToggle {panelId} {expanded} {onToggle} />
      </div>
    </div>

    <div id={panelId} hidden={!expanded} class={expanded ? "flex min-h-0 flex-1 flex-col" : undefined}>
      {#key sourceKey}
        {#if media}
          <Tabs.Content value="transcript" tabindex={-1} class="min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col">
            {#if media.segments?.length}
              <TranscriptPane segments={media.segments} onSeek={media.onSeek} />
            {:else}
              <div class="flex min-h-0 flex-1 flex-col overflow-y-auto">
                <EmptyState icon={FileText}
                  title={source.kind === "video" && media.segments ? "暂无公开文字稿" : "还没有文字稿"}
                  description={source.kind === "video" && media.segments ? "可以稍后重新检查视频的文字稿。" : "提取文字稿后即可生成摘要、知识卡片和开始 AI 对话。"}
                  class="p-6">
                  {#if media.progress}
                    <div role="status" class="flex items-center gap-2 text-sm text-muted-foreground">
                      <Spinner class="shrink-0" />
                      <span>{media.progress}</span>
                    </div>
                  {:else}
                    <Button variant="outline" size="sm" disabled={media.busy} onclick={media.onExtract}>
                      {source.kind === "video" && media.segments ? "重新检查文字稿" : "提取文字稿"}
                    </Button>
                  {/if}
                </EmptyState>
              </div>
            {/if}
          </Tabs.Content>
        {/if}
        <Tabs.Content value="chat" tabindex={-1} class="min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col">
          {#if chatOpened && (!media || hasTranscript)}
            <ContentChat {source} {models} visible={expanded && tab === "chat"} />
          {/if}
        </Tabs.Content>
        <Tabs.Content value="points" bind:ref={pointsViewport} tabindex={-1} class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
          <ReaderCards {annotations} canExtract={!media || hasTranscript} bind:filter />
        </Tabs.Content>
      {/key}
    </div>
  </Tabs.Root>
</aside>
