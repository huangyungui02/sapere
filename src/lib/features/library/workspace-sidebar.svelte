<script lang="ts">
  import {
    BookOpen, Brain, LibraryBig, Menu, Pencil, Settings, SquarePen, Trash2, X,
  } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as ContextMenu from "#lib/components/ui/context-menu/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import type { Thought } from "#lib/types.js";
  import type { ThinkingWorkspace } from "#lib/features/thinking/thinking-workspace.svelte.js";

  let {
    view, thinking, pendingCount, busy, inert = false, mobileOpen = $bindable(false),
    onNavigate, onNewThought, onSelectThought, onSettings,
  }: {
    view: "library" | "knowledge" | "thinking";
    thinking: ThinkingWorkspace;
    pendingCount: number;
    busy: boolean;
    inert?: boolean;
    mobileOpen?: boolean;
    onNavigate: (view: "library" | "knowledge") => void;
    onNewThought: () => void;
    onSelectThought: (id: string) => void;
    onSettings: () => void;
  } = $props();

  let action = $state<{ kind: "rename" | "delete"; thought: Thought } | null>(null);
  let title = $state("");
  let dialogOpen = $state(false);
  let actionError = $state("");

  function requestAction(kind: "rename" | "delete", thought: Thought) {
    action = { kind, thought };
    title = thought.title;
    actionError = "";
    dialogOpen = true;
  }

  async function confirmAction(event: SubmitEvent) {
    event.preventDefault();
    if (!action) return;
    actionError = "";
    try {
      const id = action.thought.thought_id;
      const active = thinking.activeId === id;
      const done = action.kind === "rename"
        ? await thinking.rename(id, title)
        : await thinking.delete(id);
      if (done) {
        dialogOpen = false;
        if (action.kind === "delete" && view === "thinking" && active) onNewThought();
      }
    } catch (error) {
      actionError = String(error);
    }
  }

  function navigate(target: "library" | "knowledge") {
    mobileOpen = false;
    onNavigate(target);
  }

  function newThought() {
    mobileOpen = false;
    onNewThought();
  }

  function selectThought(id: string) {
    mobileOpen = false;
    onSelectThought(id);
  }
</script>

<div class="flex h-12 shrink-0 items-center justify-between border-b bg-sidebar px-3 md:hidden" {inert}>
  <Button
    variant="ghost" size="icon-sm"
    aria-label={mobileOpen ? "关闭导航" : "打开导航"}
    aria-expanded={mobileOpen}
    onclick={() => (mobileOpen = !mobileOpen)}
  >
    {#if mobileOpen}<X aria-hidden="true" />{:else}<Menu aria-hidden="true" />{/if}
  </Button>
  <span class="text-sm font-semibold tracking-tight">Sapere</span>
  <Button variant="ghost" size="icon-sm" aria-label="设置" onclick={onSettings}>
    <Settings aria-hidden="true" />
  </Button>
</div>

<aside
  aria-label="工作空间导航"
  class={[
    "min-h-0 min-w-0 flex-col bg-sidebar px-3 text-sidebar-foreground md:flex md:w-60 md:shrink-0 md:border-r md:border-sidebar-border xl:w-64",
    mobileOpen ? "flex flex-1" : "hidden",
  ]}
  {inert}
>
  <div class="hidden h-17 shrink-0 items-center gap-2.5 px-2 md:flex">
    <BookOpen class="size-5" aria-hidden="true" />
    <span class="text-lg font-semibold tracking-tight">Sapere</span>
  </div>

  <nav aria-label="资料与知识" class="flex shrink-0 flex-col gap-1 py-2 md:py-0">
    <Button
      variant={view === "library" ? "secondary" : "ghost"}
      class="w-full justify-start gap-2.5"
      aria-current={view === "library" ? "page" : undefined}
      disabled={busy}
      onclick={() => navigate("library")}
    >
      <LibraryBig data-icon="inline-start" aria-hidden="true" /> 资料库
    </Button>
    <Button
      variant={view === "knowledge" ? "secondary" : "ghost"}
      class="w-full justify-start gap-2.5"
      aria-current={view === "knowledge" ? "page" : undefined}
      disabled={busy}
      onclick={() => navigate("knowledge")}
    >
      <Brain data-icon="inline-start" aria-hidden="true" /> 知识库
      {#if pendingCount}
        <span class="ml-auto text-xs tabular-nums text-muted-foreground">{pendingCount}</span>
      {/if}
    </Button>
  </nav>

  <div class="mt-6 flex shrink-0 flex-col gap-1">
    <h2 class="px-2 pb-1 text-xs font-medium text-muted-foreground">思考</h2>
    <Button
      variant={view === "thinking" && !thinking.activeId ? "secondary" : "ghost"}
      class="w-full justify-start gap-2.5"
      disabled={busy || thinking.creating}
      aria-current={view === "thinking" && !thinking.activeId ? "page" : undefined}
      onclick={newThought}
    >
      <SquarePen data-icon="inline-start" aria-hidden="true" /> 新的思考
    </Button>
  </div>

  <nav aria-label="历史思考" class="mt-1 min-h-0 flex-1 overflow-y-auto overscroll-contain pb-3">
    {#if thinking.loading}
      <div role="status" class="flex items-center gap-2 px-2 py-2 text-xs text-muted-foreground">
        <Spinner /> 正在读取…
      </div>
    {/if}
    <ul class="flex flex-col gap-0.5">
      {#each thinking.sessions as thought (thought.thought_id)}
        {@const selected = view === "thinking" && thinking.activeId === thought.thought_id}
        {@const actionDisabled = thinking.mutating || thinking.sendingId === thought.thought_id}
        <li class="group/row relative">
          <ContextMenu.Root>
            <ContextMenu.Trigger class="block w-full">
              <Button
                variant={selected ? "secondary" : "ghost"}
                class="h-9 w-full justify-start pr-14 text-left font-normal"
                title={thought.title}
                aria-current={selected ? "page" : undefined}
                disabled={busy || thinking.creating}
                onclick={() => selectThought(thought.thought_id)}
              >
                <span class="truncate">{thought.title}</span>
                {#if thinking.sendingId === thought.thought_id}<Spinner class="ml-auto" />{/if}
              </Button>
            </ContextMenu.Trigger>
            <ContextMenu.Content>
              <ContextMenu.Item disabled={actionDisabled} onSelect={() => requestAction("rename", thought)}>
                <Pencil aria-hidden="true" /> 重命名
              </ContextMenu.Item>
              <ContextMenu.Item variant="destructive" disabled={actionDisabled} onSelect={() => requestAction("delete", thought)}>
                <Trash2 aria-hidden="true" /> 删除
              </ContextMenu.Item>
            </ContextMenu.Content>
          </ContextMenu.Root>
          <div class="absolute inset-y-0 right-1 flex items-center gap-0.5 opacity-100 md:opacity-0 md:group-hover/row:opacity-100 md:group-focus-within/row:opacity-100">
            <Button variant="ghost" size="icon-xs" aria-label={`重命名 ${thought.title}`} title="重命名"
              disabled={actionDisabled} onclick={() => requestAction("rename", thought)}>
              <Pencil aria-hidden="true" />
            </Button>
            <Button variant="ghost" size="icon-xs" aria-label={`删除 ${thought.title}`} title="删除"
              disabled={actionDisabled} onclick={() => requestAction("delete", thought)}>
              <Trash2 aria-hidden="true" />
            </Button>
          </div>
        </li>
      {/each}
    </ul>
  </nav>

  <div class="shrink-0 border-t border-sidebar-border py-3">
    <Button variant="ghost" class="w-full justify-start gap-2.5" onclick={onSettings}>
      <Settings data-icon="inline-start" aria-hidden="true" /> 设置
    </Button>
  </div>
</aside>

<Dialog.Root bind:open={dialogOpen}>
  <Dialog.Content>
    {#if action}
      <Dialog.Header>
        <Dialog.Title>{action.kind === "rename" ? "重命名思考" : "删除思考？"}</Dialog.Title>
        {#if action.kind === "delete"}
          <Dialog.Description>「{action.thought.title}」及其所有消息将被永久删除。</Dialog.Description>
        {/if}
      </Dialog.Header>
      <form class="flex flex-col gap-4" onsubmit={confirmAction}>
        {#if action.kind === "rename"}
          <Input bind:value={title} maxlength={120} aria-label="思考标题" disabled={thinking.mutating} />
        {/if}
        {#if actionError}<p role="alert" class="text-sm text-destructive">{actionError}</p>{/if}
        <div class="flex justify-end gap-2">
          <Button variant="outline" disabled={thinking.mutating} onclick={() => (dialogOpen = false)}>取消</Button>
          <Button
            type="submit"
            variant={action.kind === "delete" ? "destructive" : "default"}
            disabled={thinking.mutating || (action.kind === "rename" && !title.trim())}
          >
            {#if thinking.mutating}<Spinner />{/if}
            {action.kind === "delete" ? "删除" : "保存"}
          </Button>
        </div>
      </form>
    {/if}
  </Dialog.Content>
</Dialog.Root>
