<script lang="ts">
  import { Plus, Sparkles, ThumbsUp, Trash2 } from "@lucide/svelte";
  import { tick } from "svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Textarea } from "#lib/components/ui/textarea/index.js";
  import type { ReaderAnnotations } from "#lib/types.js";

  let { annotations, canExtract }: {
    annotations: ReaderAnnotations;
    canExtract: boolean;
  } = $props();

  let open = $state(false);
  let content = $state("");
  let editor = $state<HTMLTextAreaElement | null>(null);
  const editorId = $props.id();

  async function openEditor() {
    open = true;
    await tick();
    editor?.focus();
  }

  async function save() {
    if (!content.trim() || annotations.busy) return;
    if (await annotations.onAddPoint(content.trim())) {
      content = "";
      open = false;
    }
  }
</script>

<div class="flex flex-col gap-4 p-5 sm:px-8">
  <div class="flex flex-wrap items-center gap-2">
    <Button variant="outline" size="sm" disabled={annotations.busy || !canExtract} onclick={annotations.onExtractPoints}>
      <Sparkles data-icon="inline-start" aria-hidden="true" />
      AI 提取
    </Button>
    <Button variant="outline" size="sm" disabled={annotations.busy} aria-expanded={open} aria-controls={open ? editorId : undefined} onclick={openEditor}>
      <Plus data-icon="inline-start" aria-hidden="true" />
      手动添加
    </Button>
  </div>
  {#if open}
    <form id={editorId} class="flex flex-col gap-2" onsubmit={(event) => {
      event.preventDefault();
      void save();
    }}>
      <Textarea bind:ref={editor} bind:value={content} aria-label="知识卡片内容" placeholder="输入知识卡片内容…" rows={5} disabled={annotations.busy} />
      <div class="flex justify-end gap-2">
        <Button variant="ghost" size="sm" disabled={annotations.busy} onclick={() => (open = false)}>取消</Button>
        <Button type="submit" size="sm" disabled={annotations.busy || !content.trim()}>保存</Button>
      </div>
    </form>
  {/if}
  {#if !canExtract}
    <p class="text-sm text-muted-foreground">提取文字稿后即可使用 AI 提取。</p>
  {/if}
  {#each annotations.points as point (point.point_id)}
    {@const useful = point.status === "useful"}
    {@const merged = Boolean(point.merged_into)}
    <article class="flex flex-col gap-2 rounded-lg border bg-card p-3 text-sm">
      <p class="text-base leading-relaxed wrap-anywhere whitespace-pre-wrap">{point.content}</p>
      <div class="flex items-center justify-end gap-1">
        {#if merged}
          <span class="mr-auto text-xs text-muted-foreground">已合并</span>
        {/if}
        <Button
          variant="ghost"
          size="icon-sm"
          class={useful ? "text-foreground" : "text-muted-foreground"}
          aria-label="有用"
          aria-pressed={useful}
          title={useful ? "取消有用" : "标记为有用"}
          disabled={annotations.busy || merged}
          onclick={() => annotations.onSetPointStatus(point.point_id, useful ? "inbox" : "useful")}
        >
          <ThumbsUp fill={useful ? "currentColor" : "none"} aria-hidden="true" />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          class="text-muted-foreground hover:text-destructive"
          aria-label="删除知识卡片"
          title="删除知识卡片"
          disabled={annotations.busy || merged}
          onclick={() => annotations.onDeletePoint(point.point_id)}
        >
          <Trash2 aria-hidden="true" />
        </Button>
      </div>
    </article>
  {/each}
</div>
