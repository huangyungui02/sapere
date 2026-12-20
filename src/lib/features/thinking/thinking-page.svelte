<script lang="ts">
  import { snapshot } from "$app/navigation";
  import { tick } from "svelte";
  import ChatConversation from "#lib/components/chat-conversation.svelte";
  import ChatInput from "#lib/components/chat-input.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import { SvelteSet } from "svelte/reactivity";
  import ThoughtSearches from "./thought-searches.svelte";
  import type { GeminiModelInfo } from "#lib/types.js";
  import type { ThinkingWorkspace } from "./thinking-workspace.svelte.js";

  let { thinking, models, onPoint }: {
    thinking: ThinkingWorkspace;
    models: GeminiModelInfo[];
    onPoint: (id: string) => void;
  } = $props();

  let scrollArea = $state<HTMLDivElement>();
  let followConversation = true;
  const messages = $derived(thinking.active?.messages ?? []);
  const hasConversation = $derived(messages.length > 0 || thinking.streaming);
  const expandedSearches = new SvelteSet<string>();

  let lastActiveId: string | null | undefined;
  snapshot({
    id: "thinking-scroll",
    capture: () => ({ top: scrollArea?.scrollTop ?? 0, expanded: [...expandedSearches] }),
    restore: (value) => {
      expandedSearches.clear();
      for (const id of value.expanded) expandedSearches.add(id);
      followConversation = false;
      void tick().then(() => scrollArea?.scrollTo(0, value.top));
    },
  });

  $effect(() => {
    const id = thinking.activeId;
    const conversationLength = messages.length + (thinking.streaming ? thinking.reply.length + thinking.pendingSearches.length + 1 : 0);
    if (id !== lastActiveId) {
      lastActiveId = id;
      followConversation = true;
    }
    if (scrollArea && conversationLength && followConversation) {
      scrollArea.scrollTop = scrollArea.scrollHeight;
    }
  });
</script>

<div class="flex min-h-0 min-w-0 flex-1 flex-col bg-background">
  <header class="flex h-14 shrink-0 items-center gap-3 border-b px-5 sm:px-8">
    <h1 class="truncate text-sm font-medium" title={thinking.active?.title}>
      {thinking.active?.title ?? "新的思考"}
    </h1>
  </header>

  {#if thinking.loading}
    <div class="flex flex-1 items-center justify-center gap-2 text-sm text-muted-foreground" role="status">
      <Spinner /> 正在读取思考记录…
    </div>
  {:else if !thinking.loaded}
    <div class="flex flex-1 flex-col items-center justify-center gap-3 px-6 text-center">
      <p role="alert" class="text-sm text-muted-foreground">{thinking.error}</p>
      <Button variant="outline" size="sm" onclick={() => void thinking.load()}>重试</Button>
    </div>
  {:else}
    <div
      bind:this={scrollArea}
      class="min-h-0 flex-1 overflow-y-auto overscroll-contain"
      onscroll={() => {
        if (scrollArea) {
          followConversation = scrollArea.scrollHeight - scrollArea.scrollTop - scrollArea.clientHeight < 48;
        }
      }}
    >
      {#if hasConversation}
        <div class="px-4 py-8 sm:px-8">
          <div class="mx-auto w-full max-w-2xl">
            <ChatConversation
              {messages}
              label="思考记录"
              streaming={thinking.streaming}
              pendingUserMessage={thinking.pendingMessage}
              streamingReply={thinking.reply}
              status={thinking.searching ? null : "正在思考…"}
            >
              {#snippet assistantContext(index)}
                <ThoughtSearches
                  searches={index === messages.length ? thinking.pendingSearches : thinking.active?.searches[index] ?? []}
                  thoughtId={thinking.activeId ?? ""}
                  expanded={expandedSearches}
                  {onPoint}
                />
              {/snippet}
            </ChatConversation>
          </div>
        </div>
      {:else}
        <div class="flex min-h-full items-end justify-center px-5 pb-8 text-center">
          <h2 class="text-2xl font-medium tracking-tight sm:text-3xl">今天想思考什么？</h2>
        </div>
      {/if}
    </div>

    {#if thinking.error}
      <p role="alert" class="mx-auto w-full max-w-2xl px-4 pb-2 text-sm text-destructive sm:px-8">
        {thinking.error}
      </p>
    {/if}

    <div class={["shrink-0", !hasConversation && "mb-[min(32vh,15rem)]"]}>
      <ChatInput
        {models}
        bind:draft={thinking.draft}
        placeholder="输入你的问题…"
        showQuickPrompts={false}
        sending={thinking.streaming}
        busy={thinking.sending || thinking.mutating}
        onSend={(text, model, level) => void thinking.send(text, model, level)}
      />
    </div>
  {/if}
</div>
