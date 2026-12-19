<script lang="ts">
  import { FileText, GalleryVerticalEnd, Sparkles, AlignLeft } from "@lucide/svelte";
  import { Tabs } from "bits-ui";
  import { tick, untrack } from "svelte";
  import TranscriptPane from "#lib/components/transcript-pane.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { ContentChatSource, GeminiModelInfo, TranscriptSegment, ReaderAnnotations } from "#lib/types.js";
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
      onExtract: () => void;
      onSeek?: (seconds: number) => void;
    };
    annotations: ReaderAnnotations;
    onToggle: () => void;
  } = $props();

  const panelId = "reader-panel-content";
  const label = $derived(media ? "文字稿、摘要、知识卡片与 AI 对话" : "摘要、知识卡片与 AI 对话");
  const hasTranscript = $derived(Boolean(media?.segments?.length));
  const tabs = $derived([
    ...(media ? [{ value: "transcript", label: "文字稿", icon: FileText, disabled: false }] : []),
    { value: "summary", label: "摘要", icon: AlignLeft, disabled: false },
    { value: "points", label: "知识卡片", icon: GalleryVerticalEnd, disabled: false },
    { value: "chat", label: "AI 对话", icon: Sparkles, disabled: Boolean(media && !hasTranscript) },
  ]);
  let tab = $state(untrack(() => media ? "transcript" : "summary"));
  let chatOpened = $state(false);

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
              <item.icon size={16} class="shrink-0" aria-hidden="true" />
              {item.label}
            </Tabs.Trigger>
          {/each}
        </Tabs.List>
      {:else}
        <div role="group" aria-label="右侧栏快捷入口" class="mr-auto flex min-w-0 items-center gap-1 lg:mr-0 lg:w-full lg:flex-col lg:py-2">
          {#each tabs as item (item.value)}
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label={`打开${item.label}`}
              title={item.label}
              aria-controls={panelId}
              disabled={item.disabled}
              onclick={() => openTab(item.value)}
            >
              <item.icon aria-hidden="true" />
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
              <div class="flex flex-col items-start gap-3 overflow-y-auto p-5 sm:px-8">
                <p class="text-sm text-muted-foreground">
                  {source.kind === "video" && media.segments
                    ? "这部视频目前没有公开文字稿。"
                    : "提取文字稿后即可生成摘要、AI 提取知识卡片和开始 AI 对话。"}
                </p>
                <Button variant="outline" size="sm" disabled={media.busy} onclick={media.onExtract}>
                  {source.kind === "video" && media.segments ? "重新检查文字稿" : "提取文字稿"}
                </Button>
              </div>
            {/if}
          </Tabs.Content>
        {/if}
        <Tabs.Content value="chat" tabindex={-1} class="min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col">
          {#if chatOpened && (!media || hasTranscript)}
            <ContentChat {source} {models} visible={expanded && tab === "chat"} />
          {/if}
        </Tabs.Content>
        <Tabs.Content value="summary" tabindex={-1} class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
          <div class="flex flex-col items-start gap-4 p-5 sm:px-8">
            {#if annotations.summary}
              <p class="text-sm leading-relaxed wrap-anywhere whitespace-pre-wrap">{annotations.summary}</p>
            {:else}
              <Button variant="outline" size="sm" disabled={annotations.busy || Boolean(media && !hasTranscript)} onclick={annotations.onGenerateSummary}>
                <Sparkles data-icon="inline-start" aria-hidden="true" />
                生成摘要
              </Button>
              {#if media && !hasTranscript}
                <p class="text-sm text-muted-foreground">请先提取文字稿。</p>
              {/if}
            {/if}
          </div>
        </Tabs.Content>
        <Tabs.Content value="points" tabindex={-1} class="min-h-0 flex-1 overflow-y-auto overscroll-contain">
          <ReaderCards {annotations} canExtract={!media || hasTranscript} />
        </Tabs.Content>
      {/key}
    </div>
  </Tabs.Root>
</aside>
