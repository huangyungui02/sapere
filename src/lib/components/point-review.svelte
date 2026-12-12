<script lang="ts">
  import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
  import { onMount, tick } from "svelte";
  import {
    ArrowUp,
    BookmarkCheck,
    BookOpen,
    Brain,
    Check,
    ChevronLeft,
    ChevronRight,
    FileText,
    Layers,
    Pencil,
    Podcast,
    RotateCcw,
    SkipForward,
    ThumbsUp,
    Trash2,
    X,
  } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as InputGroup from "#lib/components/ui/input-group/index.js";
  import * as Select from "#lib/components/ui/select/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import { Textarea } from "#lib/components/ui/textarea/index.js";
  import { renderMarkdown } from "#lib/markdown.js";
  import type {
    GeminiModelInfo,
    PointChatDelta,
    PointItem,
    PointSource,
    PointStatus,
    ThinkingLevel,
  } from "#lib/types.js";

  const QUICK_PROMPTS = [
    "帮我理解",
    "举个例子",
    "怎么应用到实际",
    "有什么前提或局限",
  ] as const;

  const THINKING_LABELS: Record<ThinkingLevel, string> = {
    minimal: "极低",
    low: "低",
    medium: "中",
    high: "高",
    xhigh: "极高",
  };

  const FALLBACK_MODELS: GeminiModelInfo[] = [
    {
      id: "gemini-4-hydrogen",
      display_name: "Gemini 4 Hydrogen",
      thinking_levels: ["low", "medium", "high", "xhigh"],
      default_thinking: "low",
    },
    {
      id: "gemini-4-neon",
      display_name: "Gemini 4 Neon",
      thinking_levels: ["low", "medium", "high", "xhigh"],
      default_thinking: "low",
    },
    {
      id: "gemini-3-flash-preview",
      display_name: "Gemini 3 Flash",
      thinking_levels: ["minimal", "low", "medium", "high"],
      default_thinking: "low",
    },
  ];

  const MODEL_STORAGE_KEY = "sapere.pointChat.model";
  const THINKING_STORAGE_KEY = "sapere.pointChat.thinking";

  const STATUS_TABS: { value: PointStatus; label: string }[] = [
    { value: "inbox", label: "待回顾" },
    { value: "useful", label: "有用" },
    { value: "settled", label: "已沉淀" },
    { value: "skipped", label: "跳过" },
  ];

  let {
    points,
    busy,
    onPointUpdated,
    onPointDeleted,
    onError,
  }: {
    points: PointItem[];
    busy: boolean;
    onPointUpdated: (point: PointItem) => void;
    onPointDeleted: (pointId: string) => void;
    onError: (message: string) => void;
  } = $props();

  let activeTab = $state<PointStatus>("inbox");
  let activePointId = $state<string | null>(null);
  let showSource = $state(false);
  let sourceLoading = $state(false);
  let sourceCache = $state<Record<string, PointSource>>({});
  let draft = $state("");
  let sendingPointId = $state<string | null>(null);
  let pendingUserMessage = $state<string | null>(null);
  let streamingReply = $state("");
  let updatingStatus = $state(false);
  let editingPointId = $state<string | null>(null);
  let editDraft = $state("");
  let savingContent = $state(false);
  let models = $state.raw<GeminiModelInfo[]>(FALLBACK_MODELS);
  let selectedModelId = $state("gemini-4-hydrogen");
  let selectedThinking = $state<ThinkingLevel | "">("low");
  let scrollContainer = $state<HTMLElement>();

  const currentModel = $derived(
    models.find((item) => item.id === selectedModelId) ?? models[0] ?? null,
  );

  const availableThinkingLevels = $derived(currentModel?.thinking_levels ?? []);

  const activeThinking = $derived.by<ThinkingLevel | null>(() => {
    if (!availableThinkingLevels.length) return null;
    if (selectedThinking && availableThinkingLevels.includes(selectedThinking)) {
      return selectedThinking;
    }
    return currentModel?.default_thinking ?? availableThinkingLevels[0] ?? null;
  });

  onMount(() => {
    try {
      const savedModel = localStorage.getItem(MODEL_STORAGE_KEY);
      if (savedModel) selectedModelId = savedModel;
      const savedThinking = localStorage.getItem(THINKING_STORAGE_KEY) as ThinkingLevel | null;
      if (savedThinking && savedThinking in THINKING_LABELS) {
        selectedThinking = savedThinking;
      }
    } catch {
      // Ignore storage access errors.
    }

    if (isTauri()) {
      void invoke<GeminiModelInfo[]>("list_gemini_models")
        .then((fetched) => {
          if (!fetched.length) return;
          models = fetched;
          if (!fetched.some((item) => item.id === selectedModelId)) {
            selectedModelId = fetched[0].id;
          }
          const matched = fetched.find((item) => item.id === selectedModelId) ?? fetched[0];
          if (
            matched.thinking_levels.length &&
            (!selectedThinking || !matched.thinking_levels.includes(selectedThinking))
          ) {
            selectedThinking = matched.default_thinking ?? matched.thinking_levels[0];
          }
        })
        .catch(() => {});
    }
  });

  function handleModelChange(nextId: string) {
    selectedModelId = nextId;
    const matched = models.find((item) => item.id === nextId);
    if (matched) {
      if (!matched.thinking_levels.length) {
        selectedThinking = "";
      } else if (!selectedThinking || !matched.thinking_levels.includes(selectedThinking)) {
        selectedThinking = matched.default_thinking ?? matched.thinking_levels[0];
      }
    }
    try {
      localStorage.setItem(MODEL_STORAGE_KEY, selectedModelId);
      if (selectedThinking) {
        localStorage.setItem(THINKING_STORAGE_KEY, selectedThinking);
      }
    } catch {
      // Ignore storage errors.
    }
  }

  function handleThinkingChange(nextLevel: string) {
    if (!(nextLevel in THINKING_LABELS)) return;
    selectedThinking = nextLevel as ThinkingLevel;
    try {
      localStorage.setItem(THINKING_STORAGE_KEY, selectedThinking);
    } catch {
      // Ignore storage errors.
    }
  }

  const counts = $derived.by(() => {
    let inbox = 0;
    let useful = 0;
    let settled = 0;
    let skipped = 0;
    for (const item of points) {
      if (item.status === "inbox") inbox += 1;
      else if (item.status === "useful") useful += 1;
      else if (item.status === "settled") settled += 1;
      else if (item.status === "skipped") skipped += 1;
    }
    return { inbox, useful, settled, skipped };
  });

  const filteredPoints = $derived(points.filter((item) => item.status === activeTab));

  const currentIndex = $derived.by(() => {
    if (!filteredPoints.length) return -1;
    if (activePointId) {
      const idx = filteredPoints.findIndex((item) => item.point_id === activePointId);
      if (idx !== -1) return idx;
    }
    return 0;
  });

  const currentPoint = $derived(
    currentIndex >= 0 ? filteredPoints[currentIndex] : null,
  );

  const isChattingCurrent = $derived(
    Boolean(currentPoint && sendingPointId === currentPoint.point_id),
  );

  const isEditingCurrent = $derived(
    Boolean(currentPoint && editingPointId === currentPoint.point_id),
  );

  const hasConversation = $derived(
    Boolean(currentPoint && (currentPoint.messages.length > 0 || isChattingCurrent)),
  );

  const currentSource = $derived(
    currentPoint ? (sourceCache[currentPoint.point_id] ?? null) : null,
  );

  const renderedSourceHtml = $derived(
    currentSource?.kind === "book_chapter"
      ? renderMarkdown(currentSource.markdown, currentSource.directory)
      : "",
  );

  function formatTimestamp(secs: number): string {
    const total = Math.max(0, Math.floor(secs));
    const hours = Math.floor(total / 3600);
    const minutes = Math.floor((total % 3600) / 60);
    const seconds = total % 60;
    const mm = String(minutes).padStart(2, "0");
    const ss = String(seconds).padStart(2, "0");
    return hours > 0 ? `${hours}:${mm}:${ss}` : `${mm}:${ss}`;
  }

  function selectTab(status: PointStatus) {
    if (activeTab === status) return;
    activeTab = status;
    activePointId = null;
    editingPointId = null;
    showSource = false;
  }

  function stepCard(delta: number) {
    if (!filteredPoints.length || currentIndex < 0) return;
    const nextIndex = (currentIndex + delta + filteredPoints.length) % filteredPoints.length;
    const next = filteredPoints[nextIndex];
    activePointId = next.point_id;
    editingPointId = null;
    scrollContainer?.scrollTo(0, 0);
    if (showSource && !sourceCache[next.point_id]) {
      void loadSource(next.point_id);
    }
  }

  function startEditing() {
    if (!currentPoint || savingContent || busy) return;
    editingPointId = currentPoint.point_id;
    editDraft = currentPoint.content;
  }

  function cancelEditing() {
    if (savingContent) return;
    editingPointId = null;
    editDraft = "";
  }

  async function saveEditedContent() {
    const target = currentPoint;
    const trimmed = editDraft.trim();
    if (!target || !trimmed || savingContent || busy) return;
    if (trimmed === target.content) {
      editingPointId = null;
      return;
    }
    if (!isTauri()) {
      onError("请在 Sapere 桌面应用中编辑认知要点。");
      return;
    }
    savingContent = true;
    try {
      const updated = await invoke<PointItem>("update_point_content", {
        pointId: target.point_id,
        content: trimmed,
      });
      onPointUpdated(updated);
      editingPointId = null;
    } catch (error) {
      onError(error instanceof Error ? error.message : String(error));
    } finally {
      savingContent = false;
    }
  }

  function handleEditKeydown(event: KeyboardEvent) {
    if (event.key === "Escape") {
      event.preventDefault();
      cancelEditing();
    } else if (event.key === "Enter" && (event.metaKey || event.ctrlKey) && !event.isComposing) {
      event.preventDefault();
      void saveEditedContent();
    }
  }

  async function loadSource(pointId: string) {
    if (!isTauri()) return;
    if (sourceCache[pointId]) return;
    sourceLoading = true;
    try {
      const source = await invoke<PointSource>("get_point_source", { pointId });
      sourceCache = { ...sourceCache, [pointId]: source };
    } catch (error) {
      onError(error instanceof Error ? error.message : String(error));
    } finally {
      sourceLoading = false;
    }
  }

  async function toggleSource() {
    if (!currentPoint) return;
    showSource = !showSource;
    if (showSource && !sourceCache[currentPoint.point_id]) {
      await loadSource(currentPoint.point_id);
    }
  }

  async function setStatus(status: PointStatus) {
    const target = currentPoint;
    if (!target || updatingStatus || busy || !isTauri()) return;
    updatingStatus = true;
    const nextCandidate =
      filteredPoints[currentIndex + 1] ?? filteredPoints[currentIndex - 1] ?? null;
    try {
      const updated = await invoke<PointItem>("update_point_status", {
        pointId: target.point_id,
        status,
      });
      if (status !== activeTab) {
        activePointId = nextCandidate?.point_id ?? null;
        if (showSource && nextCandidate && !sourceCache[nextCandidate.point_id]) {
          void loadSource(nextCandidate.point_id);
        }
      }
      onPointUpdated(updated);
      scrollContainer?.scrollTo(0, 0);
    } catch (error) {
      onError(error instanceof Error ? error.message : String(error));
    } finally {
      updatingStatus = false;
    }
  }

  async function deleteCurrentPoint() {
    const target = currentPoint;
    if (!target || updatingStatus || sendingPointId !== null || busy || !isTauri()) return;
    updatingStatus = true;
    const nextCandidate =
      filteredPoints[currentIndex + 1] ?? filteredPoints[currentIndex - 1] ?? null;
    try {
      await invoke("delete_point", { pointId: target.point_id });
      const { [target.point_id]: _, ...restCache } = sourceCache;
      sourceCache = restCache;
      activePointId = nextCandidate?.point_id ?? null;
      if (showSource && nextCandidate && !restCache[nextCandidate.point_id]) {
        void loadSource(nextCandidate.point_id);
      }
      onPointDeleted(target.point_id);
      scrollContainer?.scrollTo(0, 0);
    } catch (error) {
      onError(error instanceof Error ? error.message : String(error));
    } finally {
      updatingStatus = false;
    }
  }

  async function scrollToBottom() {
    await tick();
    if (scrollContainer) {
      scrollContainer.scrollTop = scrollContainer.scrollHeight;
    }
  }

  async function sendMessage(text: string) {
    const target = currentPoint;
    const trimmed = text.trim();
    if (!target || !trimmed || sendingPointId !== null || busy) return;
    if (!isTauri()) {
      onError("请在 Sapere 桌面应用中使用对话功能。");
      return;
    }

    const pointId = target.point_id;
    sendingPointId = pointId;
    pendingUserMessage = trimmed;
    streamingReply = "";
    draft = "";
    await scrollToBottom();

    const stream = new Channel<PointChatDelta>((event) => {
      if (sendingPointId === pointId) {
        streamingReply += event.delta;
      }
    });

    try {
      const updated = await invoke<PointItem>("chat_point", {
        pointId,
        message: trimmed,
        model: currentModel?.id ?? null,
        thinkingLevel: activeThinking,
        stream,
      });
      onPointUpdated(updated);
    } catch (error) {
      onError(error instanceof Error ? error.message : String(error));
    } finally {
      if (sendingPointId === pointId) {
        sendingPointId = null;
        pendingUserMessage = null;
        streamingReply = "";
      }
    }
  }

  function handleFormSubmit(event: SubmitEvent) {
    event.preventDefault();
    void sendMessage(draft);
  }

  function handleTextareaKeydown(event: KeyboardEvent) {
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      void sendMessage(draft);
    }
  }

  function handleWindowKeydown(event: KeyboardEvent) {
    const target = event.target;
    if (
      target instanceof HTMLInputElement ||
      target instanceof HTMLTextAreaElement ||
      target instanceof HTMLSelectElement ||
      (target instanceof HTMLElement && target.isContentEditable)
    ) {
      return;
    }
    if (event.metaKey || event.ctrlKey || event.altKey) return;
    if (event.key === "ArrowLeft") {
      event.preventDefault();
      stepCard(-1);
    } else if (event.key === "ArrowRight") {
      event.preventDefault();
      stepCard(1);
    }
  }
</script>

<svelte:window onkeydown={handleWindowKeydown} />

<div class="flex min-h-0 flex-1 flex-col overflow-hidden">
  <div class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b px-4 py-2.5 sm:px-6">
    <div class="flex items-center gap-1" role="tablist" aria-label="要点状态筛选">
      {#each STATUS_TABS as tab (tab.value)}
        <Button
          variant={activeTab === tab.value ? "secondary" : "ghost"}
          size="sm"
          role="tab"
          aria-selected={activeTab === tab.value}
          onclick={() => selectTab(tab.value)}
        >
          <span>{tab.label}</span>
          <span class="ml-1 text-xs tabular-nums text-muted-foreground">
            {counts[tab.value]}
          </span>
        </Button>
      {/each}
    </div>

    {#if filteredPoints.length > 0}
      <div class="flex items-center gap-1.5">
        <span class="mr-1 text-xs tabular-nums text-muted-foreground">
          {currentIndex + 1} / {filteredPoints.length}
        </span>
        <Button
          variant="outline"
          size="icon-sm"
          aria-label="上一张卡片"
          title="上一张（←）"
          disabled={filteredPoints.length <= 1}
          onclick={() => stepCard(-1)}
        >
          <ChevronLeft aria-hidden="true" />
        </Button>
        <Button
          variant="outline"
          size="icon-sm"
          aria-label="下一张卡片"
          title="下一张（→）"
          disabled={filteredPoints.length <= 1}
          onclick={() => stepCard(1)}
        >
          <ChevronRight aria-hidden="true" />
        </Button>
      </div>
    {/if}
  </div>

  {#if currentPoint}
    <div
      class={[
        "min-h-0 flex-1 overflow-hidden",
        showSource
          ? "grid grid-cols-1 grid-rows-[minmax(0,1fr)] lg:grid-cols-[minmax(0,1fr)_minmax(0,1.05fr)]"
          : "flex flex-col",
      ]}
    >
      <div class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div
          bind:this={scrollContainer}
          tabindex="0"
          class="flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
        >
          <div
            class={[
              "mx-auto flex w-full max-w-2xl flex-col gap-7 px-4 sm:px-8",
              hasConversation ? "py-6 sm:py-8" : "my-auto py-8",
            ]}
          >
            <article class="overflow-hidden rounded-2xl border border-border/80 bg-card text-card-foreground shadow-xs">
              <div class="p-6 sm:p-8">
                <div class="mb-4 flex items-start justify-between gap-3">
                  <div class="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted-foreground">
                    <span class="inline-flex items-center gap-1.5 font-medium text-foreground/75">
                      {#if currentPoint.source_kind === "book"}
                        <BookOpen size={13} aria-hidden="true" class="shrink-0 text-muted-foreground" />
                      {:else}
                        <Podcast size={13} aria-hidden="true" class="shrink-0 text-muted-foreground" />
                      {/if}
                      <span class="wrap-anywhere">{currentPoint.source_title}</span>
                    </span>
                    {#if currentPoint.source_subtitle}
                      <span aria-hidden="true" class="text-muted-foreground/50">·</span>
                      <span class="wrap-anywhere">{currentPoint.source_subtitle}</span>
                    {/if}
                    {#if currentPoint.source_creator}
                      <span aria-hidden="true" class="text-muted-foreground/50">·</span>
                      <span class="wrap-anywhere">{currentPoint.source_creator}</span>
                    {/if}
                  </div>

                  {#if !isEditingCurrent}
                    <Button
                      variant="ghost"
                      size="icon-xs"
                      class="-mt-0.5 -mr-1 shrink-0 text-muted-foreground hover:text-foreground"
                      aria-label="编辑要点"
                      title="编辑要点"
                      disabled={busy || updatingStatus}
                      onclick={startEditing}
                    >
                      <Pencil aria-hidden="true" />
                    </Button>
                  {/if}
                </div>

                {#if isEditingCurrent}
                  <div class="flex flex-col gap-3">
                    <Textarea
                      bind:value={editDraft}
                      rows={4}
                      disabled={savingContent}
                      placeholder="用自己的话记录这条认知要点…"
                      class="text-base/7 sm:text-[1.0625rem]/8"
                      onkeydown={handleEditKeydown}
                    />
                    <div class="flex items-center justify-end gap-1.5">
                      <Button
                        variant="ghost"
                        size="sm"
                        disabled={savingContent}
                        onclick={cancelEditing}
                      >
                        取消
                      </Button>
                      <Button
                        size="sm"
                        disabled={!editDraft.trim() || savingContent}
                        onclick={() => void saveEditedContent()}
                      >
                        {#if savingContent}
                          <Spinner data-icon="inline-start" />
                        {:else}
                          <Check data-icon="inline-start" aria-hidden="true" />
                        {/if}
                        保存
                      </Button>
                    </div>
                  </div>
                {:else}
                  <p class="whitespace-pre-line text-lg/8 font-medium tracking-tight wrap-anywhere sm:text-[1.25rem]/9">
                    {currentPoint.content}
                  </p>
                {/if}
              </div>

              <div class="flex flex-wrap items-center justify-between gap-2 border-t border-border/60 bg-muted/20 px-6 py-3 sm:px-8">
                <div class="flex flex-wrap items-center gap-2">
                  {#if currentPoint.status === "inbox"}
                    <Button
                      size="sm"
                      disabled={updatingStatus || savingContent || busy}
                      onclick={() => void setStatus("useful")}
                    >
                      <ThumbsUp data-icon="inline-start" aria-hidden="true" />
                      有用
                    </Button>
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={updatingStatus || savingContent || busy}
                      onclick={() => void setStatus("settled")}
                    >
                      <BookmarkCheck data-icon="inline-start" aria-hidden="true" />
                      沉淀
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={updatingStatus || savingContent || busy}
                      onclick={() => void setStatus("skipped")}
                    >
                      <SkipForward data-icon="inline-start" aria-hidden="true" />
                      跳过
                    </Button>
                  {:else if currentPoint.status === "useful"}
                    <Button
                      size="sm"
                      disabled={updatingStatus || savingContent || busy}
                      onclick={() => void setStatus("settled")}
                    >
                      <BookmarkCheck data-icon="inline-start" aria-hidden="true" />
                      沉淀
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={updatingStatus || savingContent || busy}
                      onclick={() => void setStatus("skipped")}
                    >
                      <SkipForward data-icon="inline-start" aria-hidden="true" />
                      跳过
                    </Button>
                  {:else if currentPoint.status === "settled"}
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={updatingStatus || savingContent || busy}
                      onclick={() => void setStatus("useful")}
                    >
                      <RotateCcw data-icon="inline-start" aria-hidden="true" />
                      退回有用
                    </Button>
                  {:else}
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={updatingStatus || savingContent || busy}
                      onclick={() => void setStatus("useful")}
                    >
                      <ThumbsUp data-icon="inline-start" aria-hidden="true" />
                      有用
                    </Button>
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={updatingStatus || savingContent || busy}
                      onclick={() => void setStatus("settled")}
                    >
                      <BookmarkCheck data-icon="inline-start" aria-hidden="true" />
                      沉淀
                    </Button>
                  {/if}
                  <Button
                    variant="ghost"
                    size="sm"
                    class="text-muted-foreground hover:text-destructive"
                    disabled={updatingStatus || savingContent || sendingPointId !== null || busy}
                    onclick={() => void deleteCurrentPoint()}
                  >
                    <Trash2 data-icon="inline-start" aria-hidden="true" />
                    移除
                  </Button>
                </div>

                <Button
                  variant={showSource ? "secondary" : "ghost"}
                  size="sm"
                  class="text-muted-foreground hover:text-foreground"
                  onclick={() => void toggleSource()}
                >
                  <FileText data-icon="inline-start" aria-hidden="true" />
                  {showSource ? "收起原文" : "查看原文"}
                </Button>
              </div>
            </article>

            {#if hasConversation}
              <section aria-label="要点对话" class="flex flex-col gap-5 pb-2">
                {#each currentPoint.messages as msg, idx (`${msg.created_at}:${idx}`)}
                  {#if msg.role === "user"}
                    <div class="flex justify-end">
                      <div class="max-w-[82%] rounded-2xl rounded-br-sm bg-muted px-4 py-2.5 text-sm/6 text-foreground wrap-anywhere whitespace-pre-wrap">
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

                {#if isChattingCurrent && pendingUserMessage}
                  <div class="flex justify-end">
                    <div class="max-w-[82%] rounded-2xl rounded-br-sm bg-muted px-4 py-2.5 text-sm/6 text-foreground wrap-anywhere whitespace-pre-wrap">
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
                        <span>正在结合原文思考…</span>
                      </div>
                    {/if}
                  </div>
                {/if}
              </section>
            {/if}
          </div>
        </div>

        <div class="shrink-0 bg-background px-4 pt-2 pb-4 sm:px-8 sm:pb-5">
          <div class="mx-auto flex max-w-2xl flex-col gap-2.5">
            {#if !hasConversation}
              <div class="flex flex-wrap items-center gap-1.5 px-1">
                {#each QUICK_PROMPTS as prompt (prompt)}
                  <Button
                    size="xs"
                    variant="outline"
                    class="h-7 rounded-full border-border/70 bg-background px-3 text-xs font-normal text-muted-foreground hover:bg-muted hover:text-foreground"
                    disabled={sendingPointId !== null || busy}
                    onclick={() => void sendMessage(prompt)}
                  >
                    {prompt}
                  </Button>
                {/each}
              </div>
            {/if}

            <form onsubmit={handleFormSubmit}>
              <InputGroup.Root class="rounded-2xl bg-background">
                <InputGroup.Textarea
                  bind:value={draft}
                  placeholder="围绕这条要点和原文继续提问…"
                  rows={1}
                  disabled={sendingPointId !== null || busy}
                  class="min-h-10 max-h-36 px-3.5 pt-2.5 pb-1 text-sm"
                  onkeydown={handleTextareaKeydown}
                />
                <InputGroup.Addon align="block-end" class="justify-between gap-2 px-2.5 pb-2">
                  <div class="flex flex-wrap items-center gap-1">
                    <Select.Root
                      type="single"
                      value={currentModel?.id ?? ""}
                      onValueChange={handleModelChange}
                      disabled={sendingPointId !== null || busy}
                    >
                      <Select.Trigger
                        size="sm"
                        aria-label="选择模型"
                        class="h-7 max-w-48 border-transparent bg-transparent px-2 text-xs font-medium text-muted-foreground shadow-none hover:bg-muted hover:text-foreground data-[size=sm]:h-7 [&_svg]:size-3.5"
                      >
                        <span class="truncate">
                          {currentModel?.display_name ?? "选择模型"}
                        </span>
                      </Select.Trigger>
                      <Select.Content align="start" side="top">
                        <Select.Group>
                          {#each models as item (item.id)}
                            <Select.Item value={item.id} label={item.display_name}>
                              {item.display_name}
                            </Select.Item>
                          {/each}
                        </Select.Group>
                      </Select.Content>
                    </Select.Root>

                    {#if availableThinkingLevels.length > 0 && activeThinking}
                      <Select.Root
                        type="single"
                        value={activeThinking}
                        onValueChange={handleThinkingChange}
                        disabled={sendingPointId !== null || busy}
                      >
                        <Select.Trigger
                          size="sm"
                          aria-label="思考深度"
                          class="h-7 border-transparent bg-transparent px-2 text-xs font-medium text-muted-foreground shadow-none hover:bg-muted hover:text-foreground data-[size=sm]:h-7 [&_svg]:size-3.5"
                        >
                          <span class="inline-flex items-center gap-1.5">
                            <Brain aria-hidden="true" />
                            <span>思考 · {THINKING_LABELS[activeThinking]}</span>
                          </span>
                        </Select.Trigger>
                        <Select.Content align="start" side="top">
                          <Select.Group>
                            {#each availableThinkingLevels as level (level)}
                              <Select.Item value={level} label={`思考 · ${THINKING_LABELS[level]}`}>
                                {THINKING_LABELS[level]}
                              </Select.Item>
                            {/each}
                          </Select.Group>
                        </Select.Content>
                      </Select.Root>
                    {/if}
                  </div>

                  <InputGroup.Button
                    type="submit"
                    size="icon-sm"
                    variant="default"
                    class="shrink-0 rounded-full"
                    aria-label="发送"
                    title="发送（Enter）"
                    disabled={!draft.trim() || sendingPointId !== null || busy}
                  >
                    {#if isChattingCurrent}
                      <Spinner />
                    {:else}
                      <ArrowUp aria-hidden="true" />
                    {/if}
                  </InputGroup.Button>
                </InputGroup.Addon>
              </InputGroup.Root>
            </form>
          </div>
        </div>
      </div>

      {#if showSource}
        <aside
          aria-labelledby="point-source-title"
          class="flex min-h-0 min-w-0 flex-col border-t bg-muted/20 lg:border-t-0 lg:border-l"
        >
          <div class="flex h-12 shrink-0 items-center justify-between gap-3 border-b bg-background/80 px-4 sm:px-5">
            <div class="min-w-0 flex-1">
              <h3 id="point-source-title" class="truncate text-sm font-semibold">
                {#if currentSource?.kind === "book_chapter"}
                  {currentSource.chapter_title}
                {:else if currentSource?.kind === "podcast"}
                  {currentSource.title}
                {:else}
                  原文
                {/if}
              </h3>
            </div>
            <Button
              variant="ghost"
              size="icon-sm"
              aria-label="关闭原文"
              onclick={() => (showSource = false)}
            >
              <X aria-hidden="true" />
            </Button>
          </div>

          <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
          <div
            tabindex="0"
            class="min-h-0 flex-1 overflow-y-auto overscroll-contain outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
          >
            {#if sourceLoading && !currentSource}
              <div class="grid h-full place-items-center p-8">
                <div class="flex items-center gap-2 text-sm text-muted-foreground">
                  <Spinner class="size-4" />
                  <span>正在加载原文…</span>
                </div>
              </div>
            {:else if currentSource?.kind === "book_chapter"}
              <div class="mx-auto max-w-3xl px-5 py-6 sm:px-8 sm:py-8">
                <article class="typeset wrap-anywhere text-[0.9375rem] sm:text-base">
                  <!-- eslint-disable-next-line svelte/no-at-html-tags -->
                  {@html renderedSourceHtml}
                </article>
              </div>
            {:else if currentSource?.kind === "podcast"}
              {#if currentSource.transcript.length}
                <ol class="mx-auto flex max-w-3xl flex-col gap-4 px-5 py-6 sm:px-8 sm:py-7">
                  {#each currentSource.transcript as segment, index (`${index}:${segment.start_secs}`)}
                    <li class="flex items-baseline gap-3 sm:gap-4">
                      <span class="shrink-0 px-1.5 py-0.5 font-mono text-xs tabular-nums text-muted-foreground">
                        {formatTimestamp(segment.start_secs)}
                      </span>
                      <p class="min-w-0 flex-1 text-[0.9375rem]/7 wrap-anywhere sm:text-base/7">
                        {segment.text}
                      </p>
                    </li>
                  {/each}
                </ol>
              {:else}
                <p class="p-6 text-sm text-muted-foreground">这期播客没有可用的转录文本。</p>
              {/if}
            {:else}
              <p class="p-6 text-sm text-muted-foreground">未能加载原文。</p>
            {/if}
          </div>
        </aside>
      {/if}
    </div>
  {:else}
    <div class="grid min-h-0 flex-1 place-items-center overflow-auto p-6 text-center">
      <div class="max-w-xs">
        <span class="mx-auto mb-4 grid size-12 place-items-center rounded-xl border bg-muted/50 text-muted-foreground">
          <Layers size={22} aria-hidden="true" />
        </span>
        <h2 class="text-lg font-semibold">
          {#if activeTab === "inbox"}
            {points.length ? "待回顾已清空" : "还没有认知要点"}
          {:else if activeTab === "useful"}
            还没有标记为有用的要点
          {:else if activeTab === "settled"}
            还没有已沉淀的要点
          {:else}
            没有跳过的要点
          {/if}
        </h2>
        <p class="mt-1.5 text-sm text-muted-foreground">
          {#if activeTab === "inbox"}
            {points.length
              ? "你已经处理完所有新提取的要点，可以切到其他标签继续整理。"
              : "在书籍中提炼章节，或在播客中提取要点后，卡片会自动出现在这里。"}
          {:else if activeTab === "useful"}
            把有启发、值得继续消化或讨论的要点标记为「有用」，会集中放在这里。
          {:else if activeTab === "settled"}
            真正理解并点击「沉淀」的要点会收入这里，作为你的核心认知库。
          {:else}
            已知或暂时用不上的要点会归档在这里。
          {/if}
        </p>
      </div>
    </div>
  {/if}
</div>
