<script lang="ts">
  import { FileText, Sparkles } from "@lucide/svelte";
  import { Tabs } from "bits-ui";
  import TranscriptPane from "#lib/components/transcript-pane.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { cn } from "#lib/utils.js";
  import type { ContentChatSource, GeminiModelInfo, TranscriptSegment } from "#lib/types.js";
  import ContentChat from "./content-chat.svelte";

  let { id, expanded, source, models, media }: {
    id: string;
    expanded: boolean;
    source: ContentChatSource;
    models: GeminiModelInfo[];
    media?: {
      segments: TranscriptSegment[] | null;
      busy: boolean;
      onExtract: () => void;
      onSeek?: (seconds: number) => void;
    };
  } = $props();

  let tab = $state("transcript");
  let chatOpened = $state(false);
  const hasTranscript = $derived(Boolean(media?.segments?.length));

  function selectTab(value: string) {
    tab = value;
    if (value === "chat") chatOpened = true;
  }

  const triggerClass = "inline-flex h-8 shrink-0 items-center gap-1.5 rounded-md px-2.5 text-sm font-medium text-muted-foreground transition-colors hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring disabled:opacity-50 data-[state=active]:bg-muted data-[state=active]:text-foreground";
</script>

<aside
  {id}
  aria-label={media ? "文字稿与 AI 对话" : "AI 对话"}
  class={cn("min-w-0 flex-col border-t bg-muted/20 lg:min-h-0 lg:border-t-0 lg:border-l", expanded ? "flex" : "hidden")}
>
  {#if media}
    <Tabs.Root value={tab} onValueChange={selectTab} class="flex min-h-0 flex-1 flex-col">
      <Tabs.List aria-label="右侧栏内容" class="flex h-14 shrink-0 items-center gap-1 border-b bg-background/80 px-4">
        <Tabs.Trigger value="transcript" class={triggerClass}>
          <FileText size={16} aria-hidden="true" />
          文字稿
        </Tabs.Trigger>
        <Tabs.Trigger value="chat" disabled={!hasTranscript} class={triggerClass}>
          <Sparkles size={16} aria-hidden="true" />
          AI 对话
        </Tabs.Trigger>
      </Tabs.List>
      <Tabs.Content value="transcript" tabindex={-1} class="min-h-0 flex-1 data-[state=active]:flex data-[state=active]:flex-col">
        {#if media.segments?.length}
          <TranscriptPane segments={media.segments} onSeek={media.onSeek} />
        {:else}
          <div class="flex flex-col items-start gap-3 p-5 sm:px-8">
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
      <Tabs.Content value="chat" tabindex={-1} class="min-h-0 flex-1">
        {#if chatOpened && hasTranscript}
          <ContentChat {source} {models} visible={expanded && tab === "chat"} />
        {/if}
      </Tabs.Content>
    </Tabs.Root>
  {:else}
    <header class="flex h-14 shrink-0 items-center gap-2 border-b bg-background/80 px-5">
      <Sparkles size={16} class="text-muted-foreground" aria-hidden="true" />
      <h3 class="text-sm font-semibold">AI 对话</h3>
    </header>
    <div class="min-h-0 flex-1">
      <ContentChat {source} {models} visible={expanded} />
    </div>
  {/if}
</aside>
