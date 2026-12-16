<script lang="ts">
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import { renderMarkdown } from "#lib/markdown.js";
  import type { PointMessage } from "#lib/types.js";

  let {
    messages,
    label = "要点对话",
    streaming,
    pendingUserMessage,
    streamingReply,
  }: {
    messages: PointMessage[];
    label?: string;
    streaming: boolean;
    pendingUserMessage: string | null;
    streamingReply: string;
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
      <div class="px-1">
        <div class="typeset text-[0.9375rem]/7 wrap-anywhere">
          <!-- eslint-disable-next-line svelte/no-at-html-tags -->
          {@html renderMarkdown(msg.content, "")}
        </div>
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
    <div class="px-1">
      {#if streamingReply}
        <div class="typeset text-[0.9375rem]/7 wrap-anywhere">
          <!-- eslint-disable-next-line svelte/no-at-html-tags -->
          {@html renderMarkdown(streamingReply, "")}
        </div>
      {:else}
        <div class="flex items-center gap-2 py-1 text-sm text-muted-foreground">
          <Spinner class="size-4" />
          <span>正在思考…</span>
        </div>
      {/if}
    </div>
  {/if}
</section>
