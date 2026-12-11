<script lang="ts">
  import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
  import { tick } from "svelte";
  import {
    ArrowUp,
    BookOpen,
    ChevronLeft,
    ChevronRight,
    Eraser,
    FileText,
    Layers,
    Podcast,
    RotateCcw,
    SkipForward,
    ThumbsUp,
    Trash2,
    X,
  } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import { renderMarkdown } from "#lib/markdown.js";
  import type { PointChatDelta, PointItem, PointSource, PointStatus } from "#lib/types.js";

  const QUICK_PROMPTS = [
    "帮我理解",
    "举个例子",
    "怎么应用到实际",
    "有什么前提或局限",
  ] as const;

  const STATUS_TABS: { value: PointStatus; label: string }[] = [
    { value: "inbox", label: "待回顾" },
    { value: "useful", label: "有用" },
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
  let scrollContainer = $state<HTMLElement>();

  const counts = $derived.by(() => {
    let inbox = 0;
    let useful = 0;
    let skipped = 0;
    for (const item of points) {
      if (item.status === "inbox") inbox += 1;
      else if (item.status === "useful") useful += 1;
      else if (item.status === "skipped") skipped += 1;
    }
    return { inbox, useful, skipped };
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
    showSource = false;
  }

  function stepCard(delta: number) {
    if (!filteredPoints.length || currentIndex < 0) return;
    const nextIndex = (currentIndex + delta + filteredPoints.length) % filteredPoints.length;
    const next = filteredPoints[nextIndex];
    activePointId = next.point_id;
    scrollContainer?.scrollTo(0, 0);
    if (showSource && !sourceCache[next.point_id]) {
      void loadSource(next.point_id);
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
        void scrollToBottom();
      }
    });

    try {
      const updated = await invoke<PointItem>("chat_point", {
        pointId,
        message: trimmed,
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
      await scrollToBottom();
    }
  }

  async function clearMessages() {
    const target = currentPoint;
    if (!target || sendingPointId !== null || busy || !isTauri()) return;
    try {
      const updated = await invoke<PointItem>("clear_point_messages", {
        pointId: target.point_id,
      });
      onPointUpdated(updated);
    } catch (error) {
      onError(error instanceof Error ? error.message : String(error));
    }
  }

  function handleFormSubmit(event: SubmitEvent) {
    event.preventDefault();
    void sendMessage(draft);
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
                <div class="mb-4 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-muted-foreground">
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

                <p class="text-lg/8 font-medium tracking-tight wrap-anywhere sm:text-[1.25rem]/9">
                  {currentPoint.content}
                </p>
              </div>

              <div class="flex flex-wrap items-center justify-between gap-2 border-t border-border/60 bg-muted/20 px-6 py-3 sm:px-8">
                <div class="flex flex-wrap items-center gap-2">
                  {#if currentPoint.status !== "useful"}
                    <Button
                      size="sm"
                      disabled={updatingStatus || busy}
                      onclick={() => void setStatus("useful")}
                    >
                      <ThumbsUp data-icon="inline-start" aria-hidden="true" />
                      有用
                    </Button>
                  {/if}
                  {#if currentPoint.status !== "skipped"}
                    <Button
                      variant="outline"
                      size="sm"
                      disabled={updatingStatus || busy}
                      onclick={() => void setStatus("skipped")}
                    >
                      <SkipForward data-icon="inline-start" aria-hidden="true" />
                      跳过
                    </Button>
                  {/if}
                  {#if currentPoint.status !== "inbox"}
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={updatingStatus || busy}
                      onclick={() => void setStatus("inbox")}
                    >
                      <RotateCcw data-icon="inline-start" aria-hidden="true" />
                      移回待回顾
                    </Button>
                  {/if}
                  <Button
                    variant="ghost"
                    size="sm"
                    class="text-muted-foreground hover:text-destructive"
                    disabled={updatingStatus || sendingPointId !== null || busy}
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
          <div class="mx-auto flex max-w-2xl flex-col gap-2">
            <div class="flex items-center justify-between gap-2">
              <div class="flex flex-wrap items-center gap-1.5">
                {#each QUICK_PROMPTS as prompt (prompt)}
                  <button
                    type="button"
                    class="rounded-full bg-muted/70 px-3 py-1 text-xs text-muted-foreground transition-colors hover:bg-muted hover:text-foreground focus-visible:outline-2 focus-visible:outline-ring disabled:pointer-events-none disabled:opacity-50"
                    disabled={sendingPointId !== null || busy}
                    onclick={() => void sendMessage(prompt)}
                  >
                    {prompt}
                  </button>
                {/each}
              </div>

              {#if currentPoint.messages.length > 0 && !isChattingCurrent}
                <Button
                  type="button"
                  variant="ghost"
                  size="icon-xs"
                  class="shrink-0 text-muted-foreground hover:text-foreground"
                  aria-label="清空对话"
                  title="清空对话"
                  disabled={busy}
                  onclick={() => void clearMessages()}
                >
                  <Eraser aria-hidden="true" />
                </Button>
              {/if}
            </div>

            <form
              class="flex items-center gap-2 rounded-2xl border border-input bg-background py-1.5 pr-1.5 pl-4 shadow-xs transition-[border-color,box-shadow] focus-within:border-ring focus-within:ring-3 focus-within:ring-ring/20"
              onsubmit={handleFormSubmit}
            >
              <input
                type="text"
                bind:value={draft}
                placeholder="围绕这条要点和原文继续提问…"
                disabled={sendingPointId !== null || busy}
                class="h-8 min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-muted-foreground disabled:opacity-50"
              />
              <Button
                type="submit"
                size="icon-sm"
                class="shrink-0 rounded-xl"
                aria-label="发送"
                title="发送"
                disabled={!draft.trim() || sendingPointId !== null || busy}
              >
                {#if isChattingCurrent}
                  <Spinner class="size-4" />
                {:else}
                  <ArrowUp aria-hidden="true" />
                {/if}
              </Button>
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
          {:else}
            没有跳过的要点
          {/if}
        </h2>
        <p class="mt-1.5 text-sm text-muted-foreground">
          {#if activeTab === "inbox"}
            {points.length
              ? "你已经处理完所有新提取的要点，可以切到「有用」或「跳过」继续回顾。"
              : "在书籍中提炼章节，或在播客中提取要点后，卡片会自动出现在这里。"}
          {:else if activeTab === "useful"}
            在「待回顾」中点击「有用」，要点就会沉淀到这里。
          {:else}
            暂时不感兴趣、以后可能想再看的要点会放在这里。
          {/if}
        </p>
      </div>
    </div>
  {/if}
</div>
