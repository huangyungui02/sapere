<script lang="ts">
  import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
  import { tick, untrack } from "svelte";
  import DeleteMergedPointDialog from "./delete-merged-point-dialog.svelte";
  import PointCard from "./point-card.svelte";
  import ChatInput from "#lib/components/chat-input.svelte";
  import ChatConversation from "#lib/components/chat-conversation.svelte";
  import PointMergePane from "./point-merge-pane.svelte";
  import PointReviewEmpty from "./point-review-empty.svelte";
  import PointReviewHeader from "./point-review-header.svelte";
  import PointSourcePane from "./point-source-pane.svelte";
  import SimilarPointsStack, {
    type SimilarPointCard,
  } from "./similar-points-stack.svelte";
  import type {
    GeminiModelInfo,
    PointChanges,
    PointChatDelta,
    PointItem,
    PointSource,
    PointStatus,
    SimilarPoint,
    ThinkingLevel,
  } from "#lib/types.js";

  const DELETED_SOURCE: PointSource = { kind: "deleted" };

  let {
    points,
    initialPoint = null,
    scope = () => true,
    models,
    busy,
    onBack,
    onPointUpdated,
    onPointsChanged,
    onError,
    onMergeOpenChange,
  }: {
    points: PointItem[];
    initialPoint?: PointItem | null;
    scope?: (point: PointItem) => boolean;
    models: GeminiModelInfo[];
    busy: boolean;
    onBack: () => void;
    onPointUpdated: (point: PointItem) => void;
    onPointsChanged: (changes: PointChanges) => void;
    onError: (message: string) => void;
    onMergeOpenChange: (open: boolean) => void;
  } = $props();

  let activeTab = $state<PointStatus>(untrack(() => initialPoint?.status ?? "pending"));
  let activePointId = $state<string | null>(untrack(() => initialPoint?.point_id ?? null));
  let expandedPointId = $state<string | null>(null);
  let showSource = $state(false);
  let loadingSources = $state<Record<string, true>>({});
  let sourceCache = $state<Record<string, PointSource>>({});
  let sendingPointId = $state<string | null>(null);
  let pendingUserMessage = $state<string | null>(null);
  let streamingReply = $state("");
  let pendingAction = $state<{ pointId: string; kind: "curate" | "skip" | "delete" } | null>(null);
  const updatingStatus = $derived(pendingAction !== null);
  let mergePointIds = $state<string[] | null>(null);
  let mergedToDelete = $state<PointItem | null>(null);
  let scrollContainer = $state<HTMLElement>();

  const availablePoints = $derived(points.filter((item) => !item.merged_into && scope(item)));
  const pointsById = $derived(new Map(points.map((item) => [item.point_id, item])));
  const counts = $derived.by(() => {
    let pending = 0;
    let curated = 0;
    let uncurated = 0;
    for (const item of availablePoints) {
      if (item.status === "pending") pending += 1;
      else if (item.status === "curated") curated += 1;
      else if (item.status === "uncurated") uncurated += 1;
    }
    return { pending, curated, uncurated };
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
  const curatedCount = $derived(points.filter((item) => item.status === "curated" && !item.merged_into).length);
  const similarPoints = $derived(
    currentPointId && curatedCount && isTauri()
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

  function stackPreviews(matches: SimilarPoint[]): SimilarPointCard[] {
    return matches.flatMap((match) => {
      const point = pointsById.get(match.point_id);
      return point?.status === "curated" && !point.merged_into
        ? [{ point, similarity: match.similarity }]
        : [];
    });
  }

  async function setStackExpanded(expanded: boolean) {
    expandedPointId = expanded ? currentPointId ?? null : null;
    await tick();
    scrollContainer
      ?.querySelector<HTMLButtonElement>(
        expanded ? "#collapse-similar-points" : "#similar-point-previews button",
      )
      ?.focus({ preventScroll: true });
  }

  async function loadSource(point: PointItem) {
    const pointId = point.point_id;
    if (!isTauri() || loadingSources[pointId] || sourceCache[pointId] || point.source_deleted) {
      return;
    }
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
    pendingAction = { pointId: target.point_id, kind: target.status === "pending" && status === "uncurated" ? "skip" : "curate" };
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
      pendingAction = null;
    }
  }

  async function deleteCurrentPoint() {
    const target = currentPoint;
    if (!target || updatingStatus || sendingPointId !== null || busy || !isTauri()) return;
    if (target.source_kind === "merged") {
      mergedToDelete = target;
      return;
    }
    pendingAction = { pointId: target.point_id, kind: "delete" };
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
      pendingAction = null;
    }
  }

  function openMerge(matches: SimilarPointCard[]) {
    if (!currentPointId || !matches.length || busy || updatingStatus || sendingPointId || mergePointIds) {
      return;
    }
    mergePointIds = [currentPointId, ...matches.map(({ point }) => point.point_id)];
    expandedPointId = currentPointId;
    onMergeOpenChange(true);
  }

  async function cancelMerge() {
    mergePointIds = null;
    onMergeOpenChange(false);
    await tick();
    scrollContainer
      ?.querySelector<HTMLButtonElement>("[data-point-merge]")
      ?.focus({ preventScroll: true });
  }

  function handleMerged(changes: PointChanges, merged: PointItem) {
    onPointsChanged(changes);
    activeTab = "curated";
    showSource = false;
    selectPoint(merged);
    mergePointIds = null;
    onMergeOpenChange(false);
    scrollContainer?.scrollTo(0, 0);
    scrollContainer?.focus({ preventScroll: true });
  }

  function handleMergedDeleted(changes: PointChanges) {
    const nextCandidate =
      filteredPoints[currentIndex + 1] ?? filteredPoints[currentIndex - 1] ?? null;
    for (const id of changes.deleted_ids) delete sourceCache[id];
    onPointsChanged(changes);
    selectPoint(nextCandidate);
    scrollContainer?.scrollTo(0, 0);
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
    if (mergePointIds || mergedToDelete) return;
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

{#snippet reviewCard(point: PointItem, similarCards: SimilarPointCard[] = [])}
  <div class="relative z-10">
    <PointCard
      {point}
      showSource={showSource && !mergePointIds}
      reviewActions={{
        disabled: busy || updatingStatus || mergePointIds !== null,
        sending: sendingPointId !== null,
        pending: pendingAction?.pointId === point.point_id ? pendingAction.kind : null,
        onSetStatus: (status) => void setStatus(status),
        onDelete: () => void deleteCurrentPoint(),
        onNext: filteredPoints.length > 1 ? () => stepCard(1) : undefined,
        onMerge: similarCards.length ? () => openMerge(similarCards) : undefined,
      }}
      onToggleSource={mergePointIds ? undefined : () => void toggleSource()}
    />
  </div>
{/snippet}

<div class="flex min-h-0 flex-1 flex-col overflow-hidden">
  <PointReviewHeader
    {activeTab}
    {counts}
    {currentIndex}
    totalCount={filteredPoints.length}
    disabled={mergePointIds !== null}
    {onBack}
    onSelectTab={selectTab}
    onStep={stepCard}
  />

  {#if currentPoint}
    <div
      class={[
        "grid min-h-0 flex-1 grid-cols-1 overflow-hidden",
        mergePointIds
          ? "grid-rows-[minmax(0,1fr)_minmax(0,1fr)] sm:grid-cols-[minmax(0,1fr)_minmax(0,1fr)] sm:grid-rows-[minmax(0,1fr)]"
          : "grid-rows-[minmax(0,1fr)]",
        showSource && !mergePointIds && "lg:grid-cols-[minmax(0,1fr)_minmax(0,1.05fr)]",
      ]}
    >
      <div
        class={[
          "flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden",
          showSource && !mergePointIds && "max-lg:hidden",
        ]}
      >
        <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
        <div
          bind:this={scrollContainer}
          tabindex="0"
          class="flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain outline-none focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-ring"
        >
          <div
            class={[
              "mx-auto flex w-full max-w-2xl flex-col gap-7 px-4 py-6",
              mergePointIds ? "xl:px-8 xl:py-8" : "sm:px-8 sm:py-8",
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
                  <SimilarPointsStack
                    cards={similarCards}
                    expanded={stackExpanded}
                    onToggle={(expanded) => void setStackExpanded(expanded)}
                  />
                {/if}
              {:catch}
                {@render reviewCard(currentPoint)}
                <p class="mt-2 px-2 text-xs text-muted-foreground">暂时无法读取相似卡片。</p>
              {/await}
            </div>

            {#if hasConversation}
              <ChatConversation
                messages={currentPoint.messages}
                streaming={isChattingCurrent}
                {pendingUserMessage}
                {streamingReply}
              />
            {/if}
          </div>
        </div>

        <div class={mergePointIds ? "hidden" : "contents"}>
          <ChatInput
            {models}
            showQuickPrompts={!hasConversation}
            sending={sendingPointId !== null}
            busy={busy || mergePointIds !== null}
            onSend={(text, model, thinking) => void sendMessage(text, model, thinking)}
          />
        </div>
      </div>

      {#if mergePointIds}
        <PointMergePane
          pointIds={mergePointIds}
          {pointsById}
          onMerged={handleMerged}
          onCancel={() => void cancelMerge()}
        />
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
    <PointReviewEmpty {activeTab} hasPoints={availablePoints.length > 0} />
  {/if}
</div>

<DeleteMergedPointDialog bind:target={mergedToDelete} onDeleted={handleMergedDeleted} />
