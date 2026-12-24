<script lang="ts">
  import { TriangleAlert } from "@lucide/svelte";
  import { untrack } from "svelte";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import * as Select from "#lib/components/ui/select/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import { Separator } from "#lib/components/ui/separator/index.js";
  import type { ModelPreferences, ThinkingLevel } from "#lib/types.js";
  import type { LibraryWorkspace } from "#lib/workspace/workspace.svelte.js";
  import SettingsProvider from "./settings-provider.svelte";

  const themes = [
    { value: "light", label: "浅色" },
    { value: "dark", label: "夜间模式" },
    { value: "system", label: "跟随系统" },
  ];
  const levelLabels: Record<ThinkingLevel, string> = { minimal: "极低", low: "低", medium: "中", high: "高", xhigh: "极高" };

  let { open = $bindable(false), theme, onThemeChange, workspace }: {
    open: boolean;
    theme: string;
    onThemeChange: (theme: string) => void;
    workspace: LibraryWorkspace;
  } = $props();

  let draft = $state<ModelPreferences | null>(null);
  let confirm = $state(false);
  let cancelling = $state(false);
  let savedSignature = "";
  const textModels = $derived([...(workspace.settings?.text_models ?? []), ...workspace.chatModels]);
  const modelOptions = $derived(Array.from(new Set(textModels.map((model) => model.id))));
  const embeddingIds = $derived(workspace.settings?.embedding_models ?? []);
  const transcriptionIds = $derived(workspace.settings?.transcription_models ?? []);
  const changed = $derived(draft !== null && JSON.stringify(draft) !== JSON.stringify(workspace.settings?.models));
  const blocked = $derived(workspace.busy || workspace.savingModels || !draft);
  const progress = $derived(workspace.embeddingProgress);

  $effect(() => {
    const saved = workspace.settings?.models;
    if (!open || !saved) return;
    const signature = JSON.stringify(saved);
    if (signature !== savedSignature || untrack(() => draft) === null) {
      draft = { ...saved };
      savedSignature = signature;
    }
  });

  function modelLabel(model: string) {
    const name = workspace.chatModels.find((item) => item.id === model)?.display_name ?? model;
    return (model.startsWith("gemini-") ? "Gemini" : "百炼") + " / " + name;
  }

  function levels(model: string): ThinkingLevel[] {
    return textModels.find((item) => item.id === model)?.thinking_levels ?? [];
  }

  function changeText(kind: "text" | "chat", value: string) {
    if (!draft) return;
    const choices = levels(value);
    draft[kind === "text" ? "text_model" : "chat_model"] = value;
    draft[kind === "text" ? "text_thinking" : "chat_thinking"] = choices[0] ?? "minimal";
  }

  async function save(confirmed = false) {
    if (!draft || blocked) return;
    if (!confirmed && draft.embedding_model !== workspace.settings?.models.embedding_model && (workspace.settings?.point_count ?? 0) > 0) {
      confirm = true;
      return;
    }
    confirm = false;
    cancelling = false;
    await workspace.saveModels($state.snapshot(draft), confirmed);
  }

  async function cancel() {
    cancelling = true;
    await workspace.cancelEmbeddingRebuild();
  }
</script>

<Dialog.Root bind:open onOpenChange={(next) => { if (!next && !workspace.savingModels) draft = null; }}>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-xl">
    <Dialog.Header>
      <Dialog.Title>设置</Dialog.Title>
      <Dialog.Description class="sr-only">调整外观、模型服务商和默认模型</Dialog.Description>
    </Dialog.Header>

    <section class="flex flex-wrap items-center justify-between gap-3">
      <h2 class="text-sm font-semibold">外观</h2>
      <Select.Root type="single" items={themes} value={theme} onValueChange={onThemeChange}>
        <Select.Trigger class="min-w-32" aria-label="外观"><Select.Value /></Select.Trigger>
        <Select.Content>
          <Select.Group>
            {#each themes as item (item.value)}
              <Select.Item value={item.value} label={item.label}>{item.label}</Select.Item>
            {/each}
          </Select.Group>
        </Select.Content>
      </Select.Root>
    </section>
    <Separator />
    <section class="flex flex-col gap-4">
      <h2 class="text-sm font-semibold">模型服务商</h2>
      <SettingsProvider provider="gemini" {workspace} />
      <SettingsProvider provider="bailian" {workspace} />
    </section>
    <Separator />
    <section class="flex flex-col gap-4">
      <h2 class="text-sm font-semibold">默认模型</h2>
      {#if draft}
        {#each [{ kind: "text" as const, label: "文本模型" }, { kind: "chat" as const, label: "对话模型" }] as item (item.kind)}
          {@const model = item.kind === "text" ? draft.text_model : draft.chat_model}
          {@const thinking = item.kind === "text" ? draft.text_thinking : draft.chat_thinking}
          {@const options = Array.from(new Set([...modelOptions, model])).map((value) => ({ value, label: modelLabel(value) }))}
          {@const thinkingOptions = levels(model).map((value) => ({ value, label: value === "minimal" && !model.startsWith("gemini-") ? "关闭" : levelLabels[value] }))}
          <div class="flex flex-col gap-2">
            <label for={item.kind + "-model"} class="text-sm font-medium">{item.label}</label>
            <div class="flex gap-2">
              <Select.Root type="single" items={options} value={model} onValueChange={(value) => changeText(item.kind, value)}>
                <Select.Trigger id={item.kind + "-model"} class="min-w-0 flex-1" disabled={blocked}><Select.Value /></Select.Trigger>
                <Select.Content>
                  <Select.Group>
                    {#each options as option (option.value)}
                      <Select.Item value={option.value} label={option.label}>{option.label}</Select.Item>
                    {/each}
                  </Select.Group>
                </Select.Content>
              </Select.Root>
              <Select.Root type="single" items={thinkingOptions} value={thinking} onValueChange={(value) => { if (draft) draft[item.kind === "text" ? "text_thinking" : "chat_thinking"] = value as ThinkingLevel; }}>
                <Select.Trigger class="w-24" aria-label={item.label + "思考程度"} disabled={blocked}><Select.Value /></Select.Trigger>
                <Select.Content>
                  <Select.Group>
                    {#each thinkingOptions as option (option.value)}
                      <Select.Item value={option.value} label={option.label}>{option.label}</Select.Item>
                    {/each}
                  </Select.Group>
                </Select.Content>
              </Select.Root>
            </div>
          </div>
        {/each}
        {#each [{ key: "embedding_model" as const, label: "向量模型", ids: embeddingIds }, { key: "transcription_model" as const, label: "音频转录模型", ids: transcriptionIds }] as field (field.key)}
          {@const options = field.ids.map((value) => ({ value, label: modelLabel(value) }))}
          <div class="flex flex-col gap-2">
            <label for={field.key} class="text-sm font-medium">{field.label}</label>
            <Select.Root type="single" items={options} value={draft[field.key]} onValueChange={(value) => { if (draft) draft[field.key] = value; }}>
              <Select.Trigger id={field.key} class="w-full" disabled={blocked}><Select.Value /></Select.Trigger>
              <Select.Content>
                <Select.Group>
                  {#each options as option (option.value)}
                    <Select.Item value={option.value} label={option.label}>{option.label}</Select.Item>
                  {/each}
                </Select.Group>
              </Select.Content>
            </Select.Root>
          </div>
        {/each}
      {/if}
      {#if progress}
        <div class="flex flex-col gap-2" role="status">
          <div class="flex items-center justify-between text-sm">
            <span class="flex items-center gap-2"><Spinner /> {progress.committing ? "正在提交新向量" : "正在重建知识库向量"}</span>
            <span>{progress.completed} / {progress.total}</span>
          </div>
          <progress class="h-2 w-full accent-primary" value={progress.completed} max={Math.max(1, progress.total)} aria-label="向量重建进度"></progress>
          <Button variant="outline" size="sm" class="self-end" disabled={progress.committing || cancelling} onclick={() => void cancel()}>
            {cancelling ? "正在取消" : "取消重建"}
          </Button>
        </div>
      {/if}
    </section>
    <Dialog.Footer>
      <Button variant="ghost" onclick={() => (open = false)}>关闭</Button>
      <Button disabled={blocked || !changed} onclick={() => void save()}>
        {#if workspace.savingModels}<Spinner data-icon="inline-start" /> 正在保存{:else}保存模型配置{/if}
      </Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>

<Dialog.Root bind:open={confirm}>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title class="flex items-center gap-2"><TriangleAlert class="size-5 text-destructive" /> 切换向量模型</Dialog.Title>
      <Dialog.Description>
        将把 {workspace.settings?.point_count ?? 0} 张知识卡片的正文发送至新模型，重新生成向量并更新主题向量。此过程可能耗时并产生 API 调用费用。
        知识卡片、摘要和历史对话将保留。重建期间可继续阅读资料。
      </Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={() => (confirm = false)}>取消</Button>
      <Button onclick={() => void save(true)}>切换并重建向量</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
