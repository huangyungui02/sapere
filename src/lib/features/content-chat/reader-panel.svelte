<script lang="ts">
  import { FileText, ListChecks, Sparkles } from "@lucide/svelte";
  import { Tabs } from "bits-ui";
  import TranscriptPane from "#lib/components/transcript-pane.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { ContentChatSource, GeminiModelInfo, TranscriptSegment } from "#lib/types.js";
  import ContentChat from "./content-chat.svelte";
  import ReaderPanelToggle from "./reader-panel-toggle.svelte";

  let { expanded, source, sourceKey, models, media, points, onToggle }: {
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
    points?: string[];
    onToggle: () => void;
  } = $props();

  const panelId = "reader-panel-content";
  const label = $derived(media ? "文字稿、AI 对话与认知要点" : "AI 对话与认知要点");
  const hasTranscript = $derived(Boolean(media?.segments?.length));
  let tab = $derived(media ? "transcript" : "chat");
  let chatOpened = $state(false);

  function selectTab(value: string) {
    tab = value;
    if (value === "chat") chatOpened = true;
  }

  const triggerClass = "inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md px-2 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring focus-visible:-outline-offset-2 disabled:opacity-50 data-[state=active]:bg-muted data-[state=active]:text-foreground";
</script>

<aside
  aria-label={label}
  class={[
    "@container order-first flex min-h-0 min-w-0 flex-col bg-muted/20 lg:order-none lg:border-l",
    expanded ? "flex-1" : "shrink-0",
  ]}
>
  <Tabs.Root value={tab} onValueChange={selectTab} class="flex min-h-0 flex-1 flex-col">
    <div class={[
      "flex h-14 shrink-0 items-center gap-2 border-b bg-background/80 px-3",
      !expanded && "lg:justify-center lg:px-0",
    ]}>
      {#if expanded}
        <Tabs.List aria-label="右侧栏内容" class="mr-auto flex min-w-0 items-center gap-1 overflow-x-auto">
          {#if media}
            <Tabs.Trigger value="transcript" class={triggerClass}>
              <FileText size={16} class="hidden shrink-0 @sm:block" aria-hidden="true" />
              文字稿
            </Tabs.Trigger>
          {/if}
          <Tabs.Trigger value="chat" disabled={Boolean(media && !hasTranscript)} class={triggerClass}>
            <Sparkles size={16} class="hidden shrink-0 @sm:block" aria-hidden="true" />
            AI 对话
          </Tabs.Trigger>
          <Tabs.Trigger value="points" class={triggerClass}>
            <ListChecks size={16} class="hidden shrink-0 @sm:block" aria-hidden="true" />
            认知要点
          </Tabs.Trigger>
        </Tabs.List>
      {:else}
        <h2 class={["mr-auto flex items-center gap-2 text-sm font-semibold", !expanded && "lg:sr-only"]}>
          {label}
        </h2>
      {/if}
      <ReaderPanelToggle {panelId} {expanded} {onToggle} />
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
                    : "提取文字稿后即可开始 AI 对话。"}
                </p>
                <Button variant="outline" size="sm" disabled={media.busy} onclick={media.onExtract}>
                  {source.kind === "video" && media.segments ? "重新检查文字稿" : "提取文字稿"}
                </Button>
              </div>
            {/if}
          </Tabs.Content>
        {/if}
        <Tabs.Content value="chat" tabindex={-1} class="min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col">
          {#if !media || (chatOpened && hasTranscript)}
            <ContentChat {source} {models} visible={expanded && tab === "chat"} />
          {/if}
        </Tabs.Content>
        <Tabs.Content
          value="points"
          tabindex={points?.length ? 0 : -1}
          class="min-h-0 flex-1 overflow-y-auto overscroll-contain focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
        >
          {#if points?.length}
            <ul class="flex list-disc flex-col gap-3 py-5 ps-9 pe-5 text-sm leading-relaxed wrap-anywhere whitespace-pre-wrap marker:text-muted-foreground sm:ps-12 sm:pe-8">
              {#each points as point, index (`${index}:${point}`)}
                <li>{point}</li>
              {/each}
            </ul>
          {/if}
        </Tabs.Content>
      {/key}
    </div>
  </Tabs.Root>
</aside>
