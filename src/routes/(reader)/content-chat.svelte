<script lang="ts">
  import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount, tick } from "svelte";
  import ChatConversation from "#lib/components/chat-conversation.svelte";
  import ChatInput from "#lib/components/chat-input.svelte";
  import { MessageCircle } from "@lucide/svelte";
  import EmptyState from "#lib/components/empty-state.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import type { ContentChatSource, GeminiModelInfo, PointChatDelta, PointMessage, ThinkingLevel } from "#lib/types.js";

  let { source, models, visible }: {
    source: ContentChatSource;
    models: GeminiModelInfo[];
    visible: boolean;
  } = $props();

  let messages = $state.raw<PointMessage[]>([]);
  let historyLoaded = $state(false);
  let loading = $state(true);
  let draft = $state("");
  let pendingMessage = $state<string | null>(null);
  let reply = $state("");
  let error = $state("");
  let scrollArea = $state<HTMLDivElement>();
  let followConversation = true;

  async function loadHistory() {
    loading = true;
    error = "";
    try {
      if (!isTauri()) throw "请在 Sapere 桌面应用中使用 AI 对话。";
      messages = await invoke<PointMessage[]>("get_content_chat", { source });
      historyLoaded = true;
    } catch (reason) {
      error = String(reason);
    } finally {
      loading = false;
    }
  }

  onMount(() => { void loadHistory(); });

  $effect(() => {
    const hasConversation = messages.length + reply.length > 0 || Boolean(pendingMessage);
    if (visible && hasConversation && followConversation) {
      void tick().then(() => {
        if (scrollArea) scrollArea.scrollTop = scrollArea.scrollHeight;
      });
    }
  });

  async function send(message: string, model: string | null, thinkingLevel: ThinkingLevel | null) {
    if (!historyLoaded || pendingMessage) return;
    followConversation = true;
    pendingMessage = message;
    reply = "";
    error = "";
    const stream = new Channel<PointChatDelta>(({ delta }) => { reply += delta; });
    try {
      messages = await invoke<PointMessage[]>("chat_with_content", {
        source, message, model, thinkingLevel, stream,
      });
    } catch (reason) {
      error = String(reason);
      draft = message;
    } finally {
      pendingMessage = null;
      reply = "";
    }
  }
</script>

<div class="flex min-h-0 flex-1 flex-col">
  <div
    bind:this={scrollArea}
    class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 py-4 sm:px-8"
    onscroll={() => {
      if (visible && scrollArea) {
        followConversation = scrollArea.scrollHeight - scrollArea.scrollTop - scrollArea.clientHeight < 48;
      }
    }}
  >
    {#if loading}
      <p role="status" class="flex items-center gap-2 text-sm text-muted-foreground">
        <Spinner class="size-4" /> 正在读取对话
      </p>
    {:else if messages.length || pendingMessage}
      <ChatConversation
        {messages}
        label="AI 对话"
        streaming={Boolean(pendingMessage)}
        pendingUserMessage={pendingMessage}
        streamingReply={reply}
      />
    {:else if historyLoaded}
      <EmptyState icon={MessageCircle} title="开始 AI 对话" description={source.kind === "chapter" ? "可以围绕本章原文提问。" : "可以围绕本篇文字稿提问。"} class="min-h-full p-4" />
    {/if}
  </div>

  {#if error}
    <div class="flex shrink-0 flex-wrap items-center gap-2 px-4 pb-2 sm:px-8">
      <p role="alert" class="text-sm text-destructive">{error}</p>
      {#if !historyLoaded}
        <Button variant="outline" size="sm" onclick={loadHistory}>重试</Button>
      {/if}
    </div>
  {/if}

  <ChatInput
    {models}
    bind:draft
    placeholder="输入你的问题"
    showQuickPrompts={false}
    sending={Boolean(pendingMessage)}
    busy={!historyLoaded}
    onSend={send}
  />
</div>
