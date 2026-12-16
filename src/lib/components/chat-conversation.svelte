<script lang="ts">
  import { Streamdown } from "svelte-streamdown";
  import Math from "svelte-streamdown/math";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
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

{#snippet assistantReply(content: string, complete: boolean)}
  <Streamdown
    {content}
    static={complete}
    baseTheme="shadcn"
    components={{ math: Math }}
    katexConfig={{ output: "htmlAndMathml", throwOnError: false }}
    class="min-w-0 px-1 text-[0.9375rem]/7 wrap-anywhere"
    allowedLinkPrefixes={["https://", "http://", "mailto:"]}
    allowedImagePrefixes={[]}
    blockedLink="label"
  />
{/snippet}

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
      {@render assistantReply(msg.content, true)}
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
    {#if streamingReply}
      {@render assistantReply(streamingReply, false)}
    {:else}
      <div class="flex items-center gap-2 px-1 py-1 text-sm text-muted-foreground">
        <Spinner class="size-4" />
        <span>正在思考…</span>
      </div>
    {/if}
  {/if}
</section>
