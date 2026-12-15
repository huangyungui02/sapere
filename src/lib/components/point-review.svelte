<script lang="ts">
  import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
  import { tick } from "svelte";
  import { ChevronLeft, ChevronRight, ChevronUp, Layers } from "@lucide/svelte";
  import PointCard from "#lib/components/point-review/point-card.svelte";
  import PointChatInput from "#lib/components/point-review/point-chat-input.svelte";
  import PointSourcePane from "#lib/components/point-review/point-source-pane.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import { renderMarkdown } from "#lib/markdown.js";
  import type {
    GeminiModelInfo,
    PointChatDelta,
    PointItem,
    PointSource,
    PointStatus,
    SimilarPoint,
    ThinkingLevel,
  } from "#lib/types.js";

  const STATUS_TABS: { value: PointStatus; label: string }[] = [
    { value: "inbox", label: "待回顾" },
    { value: "useful", label: "有用" },
    { value: "skipped", label: "跳过" },
  ];
  const DELETED_SOURCE: PointSource = { kind: "deleted" };

  let {
    points,
    models,
    busy,
    onPointUpdated,
    onPointDeleted,
    onError,
  }: {
    points: PointItem[];
    models: GeminiModelInfo[];
    busy: boolean;
    onPointUpdated: (point: PointItem) => void;
    onPointDeleted: (pointId: string) => void;
    onError: (message: string) => void;
  } = $props();

  let activeTab = $state<PointStatus>("inbox");
  let activePointId = $state<string | null>(null);
  let frontPointId = $state<string | null>(null);
  let showSource = $state(false);
  let sourceLoading = $state(false);
  let sourceCache = $state<Record<string, PointSource>>({});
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

  const reviewPoint = $derived(currentIndex >= 0 ? filteredPoints[currentIndex] : null);
  const reviewPointId = $derived(reviewPoint?.point_id);
  const currentPoint = $derived(
    (frontPointId && points.find((point) => point.point_id === frontPointId && point.status === "useful")) || reviewPoint,
  );
  const usefulCount = $derived(counts.useful);
  const similarPoints = $derived(
    reviewPointId && usefulCount && isTauri()
      ? invoke<SimilarPoint[] | null>("list_similar_points", { pointId: reviewPointId })
      : [],
  );
  const isChattingCurrent = $derived(
    Boolean(currentPoint && sendingPointId === currentPoint.point_id),
  );
  const hasConversation = $derived(
    Boolean(currentPoint && (currentPoint.messages.length > 0 || isChattingCurrent)),
  );
  const currentSource = $derived(
    currentPoint?.source_deleted
      ? DELETED_SOURCE
      : currentPoint
        ? (sourceCache[currentPoint.point_id] ?? null)
        : null,
  );

  function selectTab(status: PointStatus) {
    if (activeTab === status) return;
    activeTab = status;
    activePointId = null;
    frontPointId = null;
    showSource = false;
  }

  function stepCard(delta: number) {
    if (!filteredPoints.length || currentIndex < 0) return;
    const nextIndex = (currentIndex + delta + filteredPoints.length) % filteredPoints.length;
    const next = filteredPoints[nextIndex];
    activePointId = next.point_id;
    frontPointId = null;
    scrollContainer?.scrollTo(0, 0);
    if (showSource && !sourceCache[next.point_id]) {
      void loadSource(next.point_id);
    }
  }

  function stackPreviews(matches: SimilarPoint[]) {
    const previews = matches.flatMap((match) => {
      const point = points.find((item) => item.point_id === match.point_id && item.status === "useful");
      return point && point.point_id !== currentPoint?.point_id
        ? [{ point, similarity: match.similarity }]
        : [];
    });
    return reviewPoint && currentPoint?.point_id !== reviewPoint.point_id
      ? [{ point: reviewPoint, similarity: null }, ...previews]
      : previews;
  }

  async function showStackCard(pointId: string) {
    frontPointId = pointId === reviewPointId ? null : pointId;
    showSource = false;
    await tick();
    scrollContainer?.scrollTo(0, 0);
    scrollContainer?.focus({ preventScroll: true });
  }

  async function loadSource(pointId: string) {
    if (
      !isTauri() ||
      sourceCache[pointId] ||
      points.some((point) => point.point_id === pointId && point.source_deleted)
    ) return;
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
    if (!target || target.point_id !== reviewPointId || updatingStatus || busy || !isTauri()) return;
    updatingStatus = true;
    const nextCandidate =
      filteredPoints[currentIndex + 1] ?? filteredPoints[currentIndex - 1] ?? null;
    try {
      const updated = await invoke<PointItem>("update_point_status", {
        pointId: target.point_id,
        status,
      });
      if (target.point_id === reviewPointId && status !== activeTab) {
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
    if (
      !target ||
      target.point_id !== reviewPointId ||
      updatingStatus ||
      sendingPointId !== null ||
      busy ||
      !isTauri()
    ) return;
    updatingStatus = true;
    const nextCandidate =
      filteredPoints[currentIndex + 1] ?? filteredPoints[currentIndex - 1] ?? null;
    try {
      await invoke("delete_point", { pointId: target.point_id });
      const { [target.point_id]: _, ...restCache } = sourceCache;
      sourceCache = restCache;
      if (target.point_id === reviewPointId) {
        activePointId = nextCandidate?.point_id ?? null;
        if (showSource && nextCandidate && !restCache[nextCandidate.point_id]) {
          void loadSource(nextCandidate.point_id);
        }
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

  async function sendMessage(
    text: string,
    model: string | null,
    thinkingLevel: ThinkingLevel | null,
  ) {
    const target = currentPoint;
    if (!target || sendingPointId !== null || busy) return;
    if (!isTauri()) {
      onError("请在 Sapere 桌面应用中使用对话功能。");
      return;
    }

    const pointId = target.point_id;
    sendingPointId = pointId;
    pendingUserMessage = text;
    streamingReply = "";
    await scrollToBottom();

    const stream = new Channel<PointChatDelta>((event) => {
      if (sendingPointId === pointId) {
        streamingReply += event.delta;
      }
    });

    try {
      const updated = await invoke<PointItem>("chat_point", {
        pointId,
        message: text,
        model,
        thinkingLevel,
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
        "grid min-h-0 flex-1 grid-cols-1 overflow-hidden lg:grid-rows-[minmax(0,1fr)]",
        showSource
          ? "grid-rows-[minmax(0,1fr)] lg:grid-cols-[minmax(0,1fr)_minmax(0,1.05fr)]"
          : "grid-rows-[minmax(0,1fr)]",
      ]}
    >
      <div class={["flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden", showSource && "max-lg:hidden"]}>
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
            <div class="isolate">
              <div class="relative z-10">
                <PointCard
                  point={currentPoint}
                  showReviewActions={currentPoint.point_id === reviewPointId}
                  {showSource}
                  {busy}
                  {updatingStatus}
                  sending={sendingPointId !== null}
                  onSetStatus={(status) => void setStatus(status)}
                  onDelete={() => void deleteCurrentPoint()}
                  onToggleSource={() => void toggleSource()}
                />
              </div>

              {#await similarPoints then matches}
                {@const previews = stackPreviews(matches ?? [])}
                {#if previews.length}
                  <div role="group" aria-label="相似要点" class="flex flex-col">
                    {#each previews as { point, similarity }, index (point.point_id)}
                      <button
                        type="button"
                        class="group relative -mt-3 flex min-w-0 items-center gap-3 rounded-2xl border bg-card px-4 pt-5 pb-2.5 text-left text-card-foreground shadow-xs transition-colors hover:border-primary/40 hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring disabled:opacity-50 sm:px-5"
                        style:z-index={previews.length - index}
                        style:margin-inline={`${(index + 1) * 0.5}rem`}
                        disabled={updatingStatus}
                        onclick={() => void showStackCard(point.point_id)}
                      >
                        <span class="min-w-0 flex-1 truncate text-sm font-medium">{point.content}</span>
                        {#if similarity !== null}
                          <span class="shrink-0 text-xs tabular-nums text-muted-foreground" title="余弦相似度">
                            {similarity.toFixed(2)}
                          </span>
                        {/if}
                        <ChevronUp aria-hidden="true" class="size-4 shrink-0 text-muted-foreground group-hover:text-foreground" />
                      </button>
                    {/each}
                  </div>
                {/if}
              {:catch}
                <p class="mt-2 px-2 text-xs text-muted-foreground">暂时无法读取相似要点。</p>
              {/await}
            </div>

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
                        <span>正在思考…</span>
                      </div>
                    {/if}
                  </div>
                {/if}
              </section>
            {/if}
          </div>
        </div>

        <PointChatInput
          {models}
          showQuickPrompts={!hasConversation}
          sending={sendingPointId !== null}
          {busy}
          onSend={(text, model, thinking) => void sendMessage(text, model, thinking)}
        />
      </div>

      {#if showSource}
        <PointSourcePane
          source={currentSource}
          loading={sourceLoading}
          onClose={() => (showSource = false)}
        />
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
              ? "你已经处理完所有新提取的要点，可以切到其他标签继续整理。"
              : "在书籍中提炼章节，或在播客中提取要点后，卡片会自动出现在这里。"}
          {:else if activeTab === "useful"}
            把有启发、值得继续消化或讨论的要点标记为「有用」，会集中放在这里。
          {:else}
            已知或暂时用不上的要点会归档在这里。
          {/if}
        </p>
      </div>
    </div>
  {/if}
</div>
