<script lang="ts">
  import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
  import { tick } from "svelte";
  import { prefersReducedMotion } from "svelte/motion";
  import { fly, slide } from "svelte/transition";
  import { ChevronDown, ChevronLeft, ChevronRight, ChevronUp, Layers } from "@lucide/svelte";
  import PointCard from "#lib/components/point-review/point-card.svelte";
  import PointChatInput from "#lib/components/point-review/point-chat-input.svelte";
  import PointSourceLabel from "#lib/components/point-review/point-source-label.svelte";
  import PointSourcePane from "#lib/components/point-review/point-source-pane.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import { Textarea } from "#lib/components/ui/textarea/index.js";
  import { renderMarkdown } from "#lib/markdown.js";
  import type {
    GeminiModelInfo,
    MergedPointDeletion,
    PointChanges,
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
    onPointsChanged,
    onError,
    onMergeOpenChange,
  }: {
    points: PointItem[];
    models: GeminiModelInfo[];
    busy: boolean;
    onPointUpdated: (point: PointItem) => void;
    onPointsChanged: (changes: PointChanges) => void;
    onError: (message: string) => void;
    onMergeOpenChange: (open: boolean) => void;
  } = $props();

  let activeTab = $state<PointStatus>("inbox");
  let activePointId = $state<string | null>(null);
  let expandedPointId = $state<string | null>(null);
  let showSource = $state(false);
  let loadingSources = $state<Record<string, true>>({});
  let sourceCache = $state<Record<string, PointSource>>({});
  let sendingPointId = $state<string | null>(null);
  let pendingUserMessage = $state<string | null>(null);
  let streamingReply = $state("");
  let updatingStatus = $state(false);
  let mergeDraft = $state<{ pointIds: string[]; content: string | null; error: string } | null>(null);
  let mergeProgress = $state<"drafting" | "saving" | null>(null);
  let mergedToDelete = $state<PointItem | null>(null);
  let deleteError = $state("");
  let scrollContainer = $state<HTMLElement>();

  const availablePoints = $derived(points.filter((item) => !item.merged_into));
  const pointsById = $derived(new Map(points.map((item) => [item.point_id, item])));
  const counts = $derived.by(() => {
    let inbox = 0;
    let useful = 0;
    let skipped = 0;
    for (const item of availablePoints) {
      if (item.status === "inbox") inbox += 1;
      else if (item.status === "useful") useful += 1;
      else if (item.status === "skipped") skipped += 1;
    }
    return { inbox, useful, skipped };
  });

  const filteredPoints = $derived(availablePoints.filter((item) => item.status === activeTab));

  const currentIndex = $derived.by(() => {
    if (!filteredPoints.length) return -1;
    if (activePointId) {
      const idx = filteredPoints.findIndex((item) => item.point_id === activePointId);
      if (idx !== -1) return idx;
    }
    return 0;
  });

  const currentPoint = $derived(currentIndex >= 0 ? filteredPoints[currentIndex] : null);
  const currentPointId = $derived(currentPoint?.point_id);
  const stackExpanded = $derived(currentPointId === expandedPointId);
  const usefulCount = $derived(counts.useful);
  const similarPoints = $derived(
    currentPointId && usefulCount && isTauri()
      ? invoke<SimilarPoint[] | null>("list_similar_points", { pointId: currentPointId })
      : [],
  );
  const isChattingCurrent = $derived(
    Boolean(currentPoint && sendingPointId === currentPoint.point_id),
  );
  const hasConversation = $derived(
    Boolean(currentPoint && (currentPoint.messages.length > 0 || isChattingCurrent)),
  );
  const currentSource = $derived.by(() => {
    if (!currentPoint) return null;
    if (currentPoint.source_deleted) return DELETED_SOURCE;
    return sourceCache[currentPoint.point_id] ?? null;
  });

  function selectTab(status: PointStatus) {
    if (activeTab === status) return;
    activeTab = status;
    activePointId = null;
    expandedPointId = null;
    showSource = false;
  }

  function stepCard(delta: number) {
    if (!filteredPoints.length || currentIndex < 0) return;
    const nextIndex = (currentIndex + delta + filteredPoints.length) % filteredPoints.length;
    selectPoint(filteredPoints[nextIndex]);
    scrollContainer?.scrollTo(0, 0);
  }

  function stackPreviews(matches: SimilarPoint[]) {
    return matches.flatMap((match) => {
      const point = pointsById.get(match.point_id);
      return point?.status === "useful" && !point.merged_into
        ? [{ point, similarity: match.similarity }]
        : [];
    });
  }

  async function setStackExpanded(expanded: boolean) {
    expandedPointId = expanded ? currentPointId ?? null : null;
    await tick();
    scrollContainer?.querySelector<HTMLButtonElement>(
      expanded ? "#collapse-similar-points" : "#similar-point-previews button",
    )?.focus({ preventScroll: true });
  }

  async function loadSource(point: PointItem) {
    const pointId = point.point_id;
    if (
      !isTauri() ||
      loadingSources[pointId] ||
      sourceCache[pointId] ||
      point.source_deleted
    ) return;
    loadingSources[pointId] = true;
    try {
      const source = await invoke<PointSource>("get_point_source", { pointId });
      sourceCache = { ...sourceCache, [pointId]: source };
    } catch (error) {
      onError(error instanceof Error ? error.message : String(error));
    } finally {
      delete loadingSources[pointId];
    }
  }

  async function toggleSource() {
    if (!currentPoint) return;
    showSource = !showSource;
    if (showSource) await loadSource(currentPoint);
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
      if (target.point_id === currentPointId && status !== activeTab) {
        selectPoint(nextCandidate);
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
      updatingStatus ||
      sendingPointId !== null ||
      busy ||
      !isTauri()
    ) return;
    if (target.source_kind === "merged") {
      mergedToDelete = target;
      deleteError = "";
      return;
    }
    updatingStatus = true;
    const nextCandidate =
      filteredPoints[currentIndex + 1] ?? filteredPoints[currentIndex - 1] ?? null;
    try {
      await invoke("delete_point", { pointId: target.point_id });
      const { [target.point_id]: _, ...restCache } = sourceCache;
      sourceCache = restCache;
      if (target.point_id === currentPointId) selectPoint(nextCandidate);
      onPointsChanged({ deleted_ids: [target.point_id], updated: [] });
      scrollContainer?.scrollTo(0, 0);
    } catch (error) {
      onError(error instanceof Error ? error.message : String(error));
    } finally {
      updatingStatus = false;
    }
  }

  async function openMerge(matches: ReturnType<typeof stackPreviews>) {
    if (!currentPointId || !matches.length || busy || updatingStatus || sendingPointId || mergeDraft) return;
    mergeDraft = {
      pointIds: [currentPointId, ...matches.map(({ point }) => point.point_id)],
      content: null,
      error: "",
    };
    expandedPointId = currentPointId;
    onMergeOpenChange(true);
    void generateMergeDraft();
    await tick();
    document.getElementById("point-merge-title")?.focus({ preventScroll: true });
  }

  async function cancelMerge() {
    if (mergeProgress) return;
    mergeDraft = null;
    onMergeOpenChange(false);
    await tick();
    scrollContainer?.querySelector<HTMLButtonElement>("[data-point-merge]")?.focus({ preventScroll: true });
  }

  async function generateMergeDraft() {
    const draft = mergeDraft;
    if (!draft || mergeProgress) return;
    mergeProgress = "drafting";
    draft.error = "";
    try {
      draft.content = await invoke<string>("draft_point_merge", { pointIds: draft.pointIds });
    } catch (error) {
      draft.error = error instanceof Error ? error.message : String(error);
    } finally {
      mergeProgress = null;
    }
  }

  async function saveMerge() {
    const draft = mergeDraft;
    const content = draft?.content?.trim();
    if (!draft || !content || mergeProgress) return;
    mergeProgress = "saving";
    draft.error = "";
    try {
      const merged = await invoke<PointItem>("save_point_merge", { pointIds: draft.pointIds, content });
      const sources = draft.pointIds.flatMap((id) => {
        const point = pointsById.get(id);
        return point ? [{ ...point, merged_into: merged.point_id }] : [];
      });
      onPointsChanged({ deleted_ids: [], updated: [merged, ...sources] });
      activeTab = "useful";
      showSource = false;
      selectPoint(merged);
      mergeDraft = null;
      onMergeOpenChange(false);
      scrollContainer?.scrollTo(0, 0);
      scrollContainer?.focus({ preventScroll: true });
    } catch (error) {
      draft.error = error instanceof Error ? error.message : String(error);
    } finally {
      mergeProgress = null;
    }
  }

  async function confirmMergedDeletion(deletion: MergedPointDeletion) {
    const target = mergedToDelete;
    if (!target || updatingStatus) return;
    updatingStatus = true;
    deleteError = "";
    const nextCandidate =
      filteredPoints[currentIndex + 1] ?? filteredPoints[currentIndex - 1] ?? null;
    try {
      const changes = await invoke<PointChanges>("delete_merged_point", {
        pointId: target.point_id,
        deletion,
      });
      for (const id of changes.deleted_ids) delete sourceCache[id];
      onPointsChanged(changes);
      selectPoint(nextCandidate);
      mergedToDelete = null;
      scrollContainer?.scrollTo(0, 0);
    } catch (error) {
      deleteError = error instanceof Error ? error.message : String(error);
    } finally {
      updatingStatus = false;
    }
  }

  function selectPoint(nextPoint: PointItem | null) {
    activePointId = nextPoint?.point_id ?? null;
    expandedPointId = null;
    if (showSource) {
      if (nextPoint) void loadSource(nextPoint);
      else showSource = false;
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
    if (mergeDraft) {
      if (event.key === "Escape" && !mergeProgress) {
        event.preventDefault();
        void cancelMerge();
      }
      return;
    }
    if (mergedToDelete) return;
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

{#snippet reviewCard(point: PointItem, similarCards: ReturnType<typeof stackPreviews> = [])}
  <div class="relative z-10">
    <PointCard
      {point}
      showSource={showSource && !mergeDraft}
      reviewActions={{
        disabled: busy || updatingStatus || mergeDraft !== null,
        sending: sendingPointId !== null,
        onSetStatus: (status) => void setStatus(status),
        onDelete: () => void deleteCurrentPoint(),
        onMerge: similarCards.length ? () => void openMerge(similarCards) : undefined,
      }}
      onToggleSource={mergeDraft ? undefined : () => void toggleSource()}
    />
  </div>
{/snippet}

<div class="flex min-h-0 flex-1 flex-col overflow-hidden">
  <div class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-b px-4 py-2.5 sm:px-6">
    <div class="flex items-center gap-1" role="tablist" aria-label="要点状态筛选">
      {#each STATUS_TABS as tab (tab.value)}
        <Button
          variant={activeTab === tab.value ? "secondary" : "ghost"}
          size="sm"
          role="tab"
          aria-selected={activeTab === tab.value}
          disabled={mergeDraft !== null}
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
          disabled={filteredPoints.length <= 1 || mergeDraft !== null}
          onclick={() => stepCard(-1)}
        >
          <ChevronLeft aria-hidden="true" />
        </Button>
        <Button
          variant="outline"
          size="icon-sm"
          aria-label="下一张卡片"
          title="下一张（→）"
          disabled={filteredPoints.length <= 1 || mergeDraft !== null}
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
        "grid min-h-0 flex-1 grid-cols-1 overflow-hidden",
        mergeDraft
          ? "grid-rows-[minmax(0,1fr)_minmax(0,1fr)] sm:grid-cols-[minmax(0,1fr)_minmax(0,1fr)] sm:grid-rows-[minmax(0,1fr)]"
          : "grid-rows-[minmax(0,1fr)]",
        showSource && !mergeDraft && "lg:grid-cols-[minmax(0,1fr)_minmax(0,1.05fr)]",
      ]}
    >
      <div class={["flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden", showSource && !mergeDraft && "max-lg:hidden"]}>
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div
          bind:this={scrollContainer}
          tabindex="0"
          class="flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
        >
          <div
            class={[
              "mx-auto flex w-full max-w-2xl flex-col gap-7 px-4 py-6",
              mergeDraft ? "xl:px-8 xl:py-8" : "sm:px-8 sm:py-8",
              !hasConversation && !stackExpanded && "my-auto",
            ]}
          >
            <div class="isolate">
              {#await similarPoints}
                {@render reviewCard(currentPoint)}
              {:then matches}
                {@const similarCards = stackPreviews(matches ?? [])}
                {@render reviewCard(currentPoint, similarCards)}
                {#if similarCards.length}
                  <div role="group" aria-label="相似要点">
                    {#if !stackExpanded}
                      <div
                        id="similar-point-previews"
                        class="flex flex-col"
                        in:slide={{ duration: prefersReducedMotion.current ? 0 : 200 }}
                      >
                        {#each similarCards.slice(0, 3) as { point, similarity }, index (point.point_id)}
                          <button
                            type="button"
                            class="group relative -mt-3 flex min-w-0 items-center gap-3 rounded-2xl border bg-card px-4 pt-5 pb-2.5 text-left text-card-foreground shadow-xs transition-colors hover:border-primary/40 hover:bg-muted focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ring sm:px-5"
                            style:z-index={3 - index}
                            style:margin-inline={`${(index + 1) * 0.5}rem`}
                            aria-expanded={false}
                            aria-controls="expanded-similar-points"
                            aria-label={`展开全部 ${similarCards.length} 条相似要点`}
                            onclick={() => void setStackExpanded(true)}
                          >
                            <span class="min-w-0 flex-1 truncate text-sm font-normal">{point.content}</span>
                            <span class="shrink-0 text-xs tabular-nums text-muted-foreground" title="余弦相似度">
                              {similarity.toFixed(2)}
                            </span>
                            {#if index === 2 && similarCards.length > 3}
                              <span class="shrink-0 text-xs text-muted-foreground">共 {similarCards.length} 条</span>
                            {/if}
                            <ChevronDown aria-hidden="true" class="size-4 shrink-0 text-muted-foreground group-hover:text-foreground" />
                          </button>
                        {/each}
                      </div>
                    {/if}
                    <div id="expanded-similar-points">
                      {#if stackExpanded}
                        <div
                          class="flex flex-col gap-2.5 px-2 pt-4 pb-1 sm:px-3"
                          transition:slide={{ duration: prefersReducedMotion.current ? 0 : 240 }}
                        >
                          <Button
                            id="collapse-similar-points"
                            variant="ghost"
                            size="sm"
                            class="w-full justify-between px-2 text-foreground/80"
                            aria-label={`收起相似要点（${similarCards.length} 条）`}
                            aria-expanded={true}
                            aria-controls="expanded-similar-points"
                            onclick={() => void setStackExpanded(false)}
                          >
                            <span class="flex items-baseline gap-2 font-medium">
                              相似要点
                              <span class="text-xs tabular-nums text-muted-foreground">{similarCards.length}</span>
                            </span>
                            <ChevronUp aria-hidden="true" class="text-muted-foreground" />
                          </Button>
                          {#each similarCards as { point, similarity }, index (point.point_id)}
                            <article
                              class="rounded-xl border border-border/80 bg-card px-4 py-3 text-card-foreground sm:px-5 sm:py-4"
                              in:fly|global={{
                                y: prefersReducedMotion.current ? 0 : -8,
                                duration: prefersReducedMotion.current ? 0 : 200,
                                delay: prefersReducedMotion.current ? 0 : Math.min(index, 5) * 45,
                              }}
                            >
                              <p class="whitespace-pre-line text-base/relaxed font-normal wrap-anywhere">
                                {point.content}
                              </p>
                              <footer class="mt-2 flex items-center justify-between gap-3 text-xs text-muted-foreground">
                                <PointSourceLabel {point} />
                                <span class="shrink-0 tabular-nums" title="余弦相似度">{similarity.toFixed(2)}</span>
                              </footer>
                            </article>
                          {/each}
                        </div>
                      {/if}
                    </div>
                  </div>
                {/if}
              {:catch}
                {@render reviewCard(currentPoint)}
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

        <div class={mergeDraft ? "hidden" : "contents"}>
          <PointChatInput
            {models}
            showQuickPrompts={!hasConversation}
            sending={sendingPointId !== null}
            busy={busy || mergeDraft !== null}
            onSend={(text, model, thinking) => void sendMessage(text, model, thinking)}
          />
        </div>
      </div>

      {#if mergeDraft}
        <aside
          aria-labelledby="point-merge-title"
          class="flex min-h-0 min-w-0 flex-col border-t bg-muted/20 sm:border-t-0 sm:border-l"
        >
          <header class="flex h-12 shrink-0 items-center border-b bg-background/80 px-4 sm:px-5">
            <h3 id="point-merge-title" tabindex="-1" class="text-sm font-semibold focus:outline-none">
              合并 {mergeDraft.pointIds.length} 条要点
            </h3>
          </header>
          <div class="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto overscroll-contain p-4 xl:p-8">
            {#if mergeDraft.content !== null}
              <Textarea
                aria-label="合并后的要点正文"
                class="field-sizing-fixed min-h-28 flex-1 resize-none px-4 py-3 text-base/7 sm:text-lg/8 md:text-lg/8"
                bind:value={mergeDraft.content}
                disabled={mergeProgress !== null}
              />
            {/if}
            {#if mergeProgress}
              <div role="status" class="flex shrink-0 items-center gap-2 text-sm text-muted-foreground">
                <Spinner />
                {mergeProgress === "drafting" ? "正在生成合并草稿…" : "正在生成向量并保存…"}
              </div>
            {/if}
            {#if mergeDraft.error}
              <p role="alert" class="text-sm text-destructive">{mergeDraft.error}</p>
            {/if}
          </div>
          <footer class="flex shrink-0 flex-wrap justify-end gap-2 border-t bg-background/80 px-4 py-3 sm:px-5">
            <Button variant="outline" disabled={mergeProgress !== null} onclick={() => void cancelMerge()}>
              取消
            </Button>
            {#if mergeDraft.content !== null}
              <Button disabled={mergeProgress !== null || !mergeDraft.content.trim()} onclick={() => void saveMerge()}>
                保存
              </Button>
            {:else if !mergeProgress}
              <Button onclick={() => void generateMergeDraft()}>重新生成</Button>
            {/if}
          </footer>
        </aside>
      {:else if showSource}
        <PointSourcePane
          source={currentSource}
          {pointsById}
          loading={Boolean(currentPointId && loadingSources[currentPointId])}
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

<Dialog.Root open={mergedToDelete !== null} onOpenChange={(open) => {
  if (!open && !updatingStatus) mergedToDelete = null;
}}>
  <Dialog.Content
    class="sm:max-w-lg"
    showCloseButton={false}
    escapeKeydownBehavior={updatingStatus ? "ignore" : "close"}
    interactOutsideBehavior="ignore"
  >
    <Dialog.Header>
      <Dialog.Title>删除合并要点</Dialog.Title>
      <Dialog.Description>
        恢复要点会把本次合并前的要点放回「有用」。一起删除会同时移除所有层级的参与要点。
      </Dialog.Description>
    </Dialog.Header>
    {#if deleteError}
      <p role="alert" class="text-sm text-destructive">{deleteError}</p>
    {/if}
    <Dialog.Footer>
      <Button variant="outline" disabled={updatingStatus} onclick={() => (mergedToDelete = null)}>取消</Button>
      <Button variant="outline" disabled={updatingStatus} onclick={() => void confirmMergedDeletion("restore")}>
        删除并恢复要点
      </Button>
      <Button variant="destructive" disabled={updatingStatus} onclick={() => void confirmMergedDeletion("delete_all")}>
        一起删除
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
