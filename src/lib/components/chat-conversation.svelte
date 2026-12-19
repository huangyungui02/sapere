<script lang="ts">
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import ChatMarkdown from "#lib/features/markdown/chat-markdown.svelte";
  import type { PointMessage } from "#lib/types.js";
  import type { Snippet } from "svelte";

  let {
    messages,
    label = "卡片对话",
    streaming,
    pendingUserMessage,
    streamingReply,
    status = "正在思考…",
    assistantContext,
  }: {
    messages: PointMessage[];
    label?: string;
    streaming: boolean;
    pendingUserMessage: string | null;
    streamingReply: string;
    status?: string | null;
    assistantContext?: Snippet<[number]>;
  } = $props();
</script>

<section aria-label={label} class="flex flex-col gap-5 pb-2">
  {#each messages as msg, idx (`${msg.created_at}:${idx}`)}
    {#if msg.role === "user"}
      <div class="flex justify-end">
        <div
          class="max-w-[82%] rounded-2xl rounded-br-sm bg-muted px-4 py-2.5 text-sm/6 text-foreground wrap-anywhere whitespace-pre-wrap"
        >
          {msg.content}
        </div>
      </div>
    {:else}
      <div class="flex flex-col gap-2">
        {@render assistantContext?.(idx)}
        <ChatMarkdown content={msg.content} complete />
      </div>
    {/if}
  {/each}

  {#if streaming && pendingUserMessage}
    <div class="flex justify-end">
      <div
        class="max-w-[82%] rounded-2xl rounded-br-sm bg-muted px-4 py-2.5 text-sm/6 text-foreground wrap-anywhere whitespace-pre-wrap"
      >
        {pendingUserMessage}
      </div>
    </div>
    <div class="flex flex-col gap-2">
      {@render assistantContext?.(messages.length)}
      {#if streamingReply}
        <ChatMarkdown content={streamingReply} complete={false} />
      {:else if status}
        <div role="status" class="flex items-center gap-2 px-1 py-1 text-sm text-muted-foreground">
          <Spinner class="size-4" />
          <span>{status}</span>
        </div>
      {/if}
    </div>
  {/if}
</section>
