<script lang="ts">
  import { Plus, Sparkles, Bookmark, Trash2, ListChecks, Check, Play, GalleryVerticalEnd } from "@lucide/svelte";
  import EmptyState from "#lib/components/empty-state.svelte";
  import { tick } from "svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import * as Select from "#lib/components/ui/select/index.js";
  import { Textarea } from "#lib/components/ui/textarea/index.js";
  import type { ReaderAnnotations, PointFilter } from "./reader-annotations.js";

  let { annotations, canExtract, filter = $bindable("all") }: {
    annotations: ReaderAnnotations;
    canExtract: boolean;
    filter?: PointFilter;
  } = $props();

  let open = $state(false);
  let content = $state("");
  let editor = $state<HTMLTextAreaElement | null>(null);
  const editorId = $props.id();
  let selecting = $state(false);
  let selectedIds = $state<string[]>([]);
  let confirmDelete = $state(false);
  const saving = $derived(annotations.pending?.kind === "add-point");
  const extracting = $derived(annotations.pending?.kind === "extract-points");
  const updatingStatus = $derived(annotations.pending?.kind === "set-points-status");
  const deleting = $derived(annotations.pending?.kind === "delete-points");
  const filters: { value: PointFilter; label: string }[] = [
    { value: "all", label: "全部" },
    { value: "pending", label: "待回顾" },
    { value: "uncurated", label: "未沉淀" },
    { value: "curated", label: "已沉淀" },
  ];
  const statusOrder = { pending: 0, uncurated: 1, curated: 2 };
  const activePoints = $derived(annotations.points.filter((point) => !point.merged_into));
  const visiblePoints = $derived(annotations.points
    .filter((point) => filter === "all" || (!point.merged_into && point.status === filter))
    .sort((a, b) => (a.merged_into ? 3 : statusOrder[a.status]) - (b.merged_into ? 3 : statusOrder[b.status]) || a.position - b.position));
  const availablePoints = $derived(visiblePoints.filter((point) => !point.merged_into));
  const filterItems = $derived(filters.map((item) => ({
    ...item, count: item.value === "all" ? annotations.points.length : activePoints.filter((point) => point.status === item.value).length,
  })));

  function selectFilter(value: string) {
    filter = filters.find((item) => item.value === value)?.value ?? "all";
    endSelection();
  }
  const selectedPoints = $derived(availablePoints.filter((point) => selectedIds.includes(point.point_id)));
  const pointsToCurate = $derived(selectedPoints.filter((point) => point.status !== "curated"));
  const allSelected = $derived(availablePoints.length > 0 && selectedPoints.length === availablePoints.length);

  function startSelection() {
    open = false;
    selecting = true;
  }

  function endSelection() {
    selecting = false;
    selectedIds = [];
  }

  function toggleSelection(pointId: string) {
    selectedIds = selectedIds.includes(pointId)
      ? selectedIds.filter((id) => id !== pointId)
      : [...selectedIds, pointId];
  }

  function toggleAll() {
    selectedIds = allSelected ? [] : availablePoints.map((point) => point.point_id);
  }

  async function curateSelected() {
    if (!pointsToCurate.length || annotations.busy) return;
    if (await annotations.onSetPointsStatus(pointsToCurate.map((point) => point.point_id), "curated")) endSelection();
  }

  async function deleteSelected() {
    if (!selectedPoints.length || annotations.busy) return;
    if (await annotations.onDeletePoints(selectedPoints.map((point) => point.point_id))) {
      confirmDelete = false;
      endSelection();
    }
  }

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

<div class="@container flex flex-col gap-4 p-5 sm:px-8">
  {#if selecting}
    <div class="-m-0.5 flex items-center gap-2 overflow-x-auto p-0.5">
      <Button variant="outline" size="sm" disabled={annotations.busy || !pointsToCurate.length} aria-label="沉淀" title="沉淀" onclick={curateSelected}>
        {#if updatingStatus}
          <Spinner data-icon="inline-start" aria-label="正在沉淀" />
        {:else}
          <Bookmark data-icon="inline-start" aria-hidden="true" />
        {/if}
        <span class="hidden @[18rem]:inline">沉淀</span>
      </Button>
      <Button variant="outline" size="sm" disabled={annotations.busy || !selectedPoints.length} aria-label="删除" title="删除" onclick={() => (confirmDelete = true)}>
        <Trash2 data-icon="inline-start" aria-hidden="true" />
        <span class="hidden @[18rem]:inline">删除</span>
      </Button>
      <Button variant="outline" size="sm" class="aria-pressed:bg-muted" disabled={annotations.busy || !availablePoints.length} aria-pressed={allSelected} aria-label="全选" title={allSelected ? "取消全选" : "全选"} onclick={toggleAll}>
        <ListChecks data-icon="inline-start" aria-hidden="true" />
        <span class="hidden @[18rem]:inline">全选</span>
      </Button>
      <Button variant="outline" size="sm" disabled={annotations.busy} onclick={endSelection}>取消</Button>
      <span class="sr-only" aria-live="polite">已选 {selectedPoints.length} 张</span>
    </div>
  {:else if annotations.points.length}
    <div class="flex flex-wrap items-center gap-1.5">
      <Select.Root type="single" value={filter} onValueChange={selectFilter}>
        <Select.Trigger size="sm" aria-label="知识卡片分类">
          {filterItems.find((item) => item.value === filter)?.label}
          <span class="text-xs tabular-nums text-muted-foreground">{visiblePoints.length}</span>
        </Select.Trigger>
        <Select.Content>
          <Select.Group>
            {#each filterItems as item (item.value)}
              <Select.Item value={item.value} label={item.label}>
                <span class="flex-1">{item.label}</span>
                <span class="text-xs tabular-nums text-muted-foreground">{item.count}</span>
              </Select.Item>
            {/each}
          </Select.Group>
        </Select.Content>
      </Select.Root>
      <Button variant="outline" size="sm" class="ml-auto" disabled={annotations.busy || !activePoints.length} aria-label="回顾" title="开始回顾" onclick={annotations.onReview}>
        <Play data-icon="inline-start" aria-hidden="true" />
        <span class="hidden @[21rem]:inline">回顾</span>
      </Button>
      <Button variant="outline" size="sm" disabled={annotations.busy} aria-label="手动添加" title="手动添加" aria-expanded={open} aria-controls={open ? editorId : undefined} onclick={openEditor}>
        <Plus data-icon="inline-start" aria-hidden="true" />
        <span class="hidden @[21rem]:inline">添加</span>
      </Button>
      {#if availablePoints.length}
        <Button variant="outline" size="sm" disabled={annotations.busy} aria-label="批量选择" title="批量选择" onclick={startSelection}>
          <ListChecks data-icon="inline-start" aria-hidden="true" />
          <span class="hidden @[21rem]:inline">选择</span>
        </Button>
      {/if}
    </div>
  {/if}
  {#if open}
    <form id={editorId} class="flex flex-col gap-2" onsubmit={(event) => {
      event.preventDefault();
      void save();
    }}>
      <Textarea bind:ref={editor} bind:value={content} aria-label="知识卡片内容" placeholder="输入知识卡片内容" rows={5} disabled={annotations.busy} />
      <div class="flex justify-end gap-2">
        <Button variant="ghost" size="sm" disabled={annotations.busy} onclick={() => (open = false)}>取消</Button>
        <Button type="submit" size="sm" disabled={annotations.busy || !content.trim()}>
          {#if saving}<Spinner data-icon="inline-start" /> 正在保存{:else}保存{/if}
        </Button>
      </div>
    </form>
  {/if}
  {#if !annotations.points.length && !open && !selecting}
    <EmptyState icon={GalleryVerticalEnd} title="还没有知识卡片" description={canExtract ? "使用 AI 提取或手动记录有价值的知识。" : "提取文字稿后即可使用 AI 提取，也可以手动添加卡片。"} class="min-h-56 border p-5">
      <Button variant="outline" size="sm" disabled={annotations.busy || !canExtract} onclick={annotations.onExtractPoints}>
        {#if extracting}<Spinner data-icon="inline-start" /> 提取中{:else}<Sparkles data-icon="inline-start" aria-hidden="true" /> AI 提取{/if}
      </Button>
      <Button variant="outline" size="sm" disabled={annotations.busy} onclick={openEditor}>
        <Plus data-icon="inline-start" aria-hidden="true" /> 手动添加
      </Button>
    </EmptyState>
  {:else if !visiblePoints.length && annotations.points.length}
    <EmptyState icon={GalleryVerticalEnd} title="没有符合当前分类的知识卡片" class="p-5">
      <Button variant="outline" size="sm" onclick={() => selectFilter("all")}>查看全部卡片</Button>
    </EmptyState>
  {/if}
  {#each visiblePoints as point (point.point_id)}
    {@const curated = point.status === "curated"}
    {@const merged = Boolean(point.merged_into)}
    {@const selected = selecting && !merged && selectedIds.includes(point.point_id)}
    {@const processingPoint = annotations.pending?.pointIds?.includes(point.point_id)}
    {@const selectionId = `${editorId}-${point.point_id}`}
    {@const contentId = `${selectionId}-content`}
    <article class={[
      "relative flex min-w-0 flex-col gap-2 rounded-lg border bg-card p-3 text-sm transition-colors",
      selected && "border-primary",
    ]}>
      <p id={contentId} class="text-[15px]/6 font-normal wrap-anywhere whitespace-pre-wrap">{point.content}</p>
      <div class="flex items-center justify-end gap-2">
        {#if selecting && !merged}
          <div class="mr-auto flex size-8 shrink-0 items-center justify-start">
            <input id={selectionId} type="checkbox" class="peer sr-only" aria-labelledby={contentId} checked={selected} disabled={annotations.busy} onchange={() => toggleSelection(point.point_id)} />
            <span class="flex size-5 items-center justify-center rounded-full border border-muted-foreground/60 text-primary-foreground transition-colors peer-checked:border-primary peer-checked:bg-primary peer-focus-visible:ring-2 peer-focus-visible:ring-ring peer-focus-visible:ring-offset-2 peer-disabled:opacity-50" aria-hidden="true">
              {#if selected}<Check class="size-3.5" />{/if}
            </span>
          </div>
        {/if}
        {#if merged}
          <span class="mr-auto text-xs text-muted-foreground">已合并</span>
        {/if}
        <Button
          variant="ghost"
          size="sm"
          class={curated ? "text-xs text-foreground" : "text-xs text-muted-foreground"}
          aria-label={curated ? "已沉淀，取消沉淀" : "沉淀"}
          aria-pressed={curated}
          title={curated ? "取消沉淀" : "沉淀"}
          disabled={annotations.busy || merged || selecting}
          onclick={() => annotations.onSetPointsStatus([point.point_id], curated ? "uncurated" : "curated")}
        >
          {#if !selecting && updatingStatus && processingPoint}
            <Spinner data-icon="inline-start" aria-label="正在更新沉淀状态" />
          {:else}
            <Bookmark class="size-3.5" data-icon="inline-start" fill={curated ? "currentColor" : "none"} aria-hidden="true" />
          {/if}
          {curated ? "已沉淀" : "沉淀"}
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          class="text-muted-foreground/65 hover:text-destructive"
          aria-label="删除知识卡片"
          title="删除知识卡片"
          disabled={annotations.busy || merged || selecting}
          onclick={() => annotations.onDeletePoints([point.point_id])}
        >
          {#if !selecting && deleting && processingPoint}
            <Spinner aria-label="正在删除" />
          {:else}
            <Trash2 class="size-3.5" aria-hidden="true" />
          {/if}
        </Button>
      </div>
      {#if selecting && !merged}
        <label for={selectionId} class="absolute inset-0 cursor-pointer rounded-lg">
          <span class="sr-only">选择知识卡片</span>
        </label>
      {/if}
    </article>
  {/each}
</div>

<Dialog.Root bind:open={confirmDelete}>
  <Dialog.Content showCloseButton={false} escapeKeydownBehavior={deleting ? "ignore" : "close"} interactOutsideBehavior={deleting ? "ignore" : "close"}>
    <Dialog.Header>
      <Dialog.Title>删除 {deleting ? annotations.pending?.pointIds?.length ?? selectedPoints.length : selectedPoints.length} 张知识卡片？</Dialog.Title>
      <Dialog.Description>所选知识卡片将从知识库中永久删除。</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" disabled={annotations.busy} onclick={() => (confirmDelete = false)}>取消</Button>
      <Button variant="destructive" disabled={annotations.busy || !selectedPoints.length} onclick={deleteSelected}>
        {#if deleting}<Spinner data-icon="inline-start" /> 正在删除{:else}删除{/if}
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
