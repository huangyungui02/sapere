<script lang="ts">
  import { onMount } from "svelte";
  import { ArrowUp, Brain } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as InputGroup from "#lib/components/ui/input-group/index.js";
  import * as Select from "#lib/components/ui/select/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import type { GeminiModelInfo, ThinkingLevel } from "#lib/types.js";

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

  const MODEL_STORAGE_KEY = "sapere.pointChat.model";
  const THINKING_STORAGE_KEY = "sapere.pointChat.thinking";

  let {
    models,
    draft = $bindable(""),
    placeholder = "围绕这条要点和原文继续提问…",
    showQuickPrompts,
    sending,
    busy,
    onSend,
  }: {
    models: GeminiModelInfo[];
    draft?: string;
    placeholder?: string;
    showQuickPrompts: boolean;
    sending: boolean;
    busy: boolean;
    onSend: (text: string, model: string | null, thinking: ThinkingLevel | null) => void;
  } = $props();

  let selectedModelId = $state("gemini-4-hydrogen");
  let selectedThinking = $state<ThinkingLevel | "">("low");

  const currentModel = $derived(
    models.find((item) => item.id === selectedModelId) ?? models[0] ?? null,
  );
  const hasModel = $derived(currentModel !== null);
  const inputDisabled = $derived(!hasModel || sending || busy);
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

  function submit(text: string) {
    const trimmed = text.trim();
    if (!trimmed || !currentModel || sending || busy) return;
    draft = "";
    onSend(trimmed, currentModel.id, activeThinking);
  }

  function handleFormSubmit(event: SubmitEvent) {
    event.preventDefault();
    submit(draft);
  }

  function handleTextareaKeydown(event: KeyboardEvent) {
    if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {
      event.preventDefault();
      submit(draft);
    }
  }
</script>

<div class="shrink-0 bg-background px-4 pt-2 pb-4 sm:px-8 sm:pb-5">
  <div class="mx-auto flex max-w-2xl flex-col gap-2.5">
    {#if showQuickPrompts}
      <div class="flex flex-wrap items-center gap-1.5 px-1">
        {#each QUICK_PROMPTS as prompt (prompt)}
          <Button
            size="xs"
            variant="outline"
            class="h-7 rounded-full border-border/70 bg-background px-3 text-xs font-normal text-muted-foreground hover:bg-muted hover:text-foreground"
            disabled={inputDisabled}
            onclick={() => submit(prompt)}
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
          placeholder={hasModel
            ? placeholder
            : "暂无可用模型，请检查网络或设置中的 Gemini API Key"}
          aria-label="输入问题"
          rows={1}
          disabled={inputDisabled}
          class="min-h-10 max-h-36 px-3.5 pt-2.5 pb-1 text-sm"
          onkeydown={handleTextareaKeydown}
        />
        <InputGroup.Addon align="block-end" class="justify-between gap-2 px-2.5 pb-2">
          <div class="flex flex-wrap items-center gap-1">
            <Select.Root
              type="single"
              value={currentModel?.id ?? ""}
              onValueChange={handleModelChange}
              disabled={inputDisabled}
            >
              <Select.Trigger
                size="sm"
                aria-label="选择模型"
                class="h-7 max-w-48 border-transparent bg-transparent px-2 text-xs font-medium text-muted-foreground shadow-none hover:bg-muted hover:text-foreground data-[size=sm]:h-7 [&_svg]:size-3.5"
              >
                <span class="truncate">
                  {currentModel?.display_name ?? "暂无可用模型"}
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
                disabled={sending || busy}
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
            disabled={!draft.trim() || inputDisabled}
          >
            {#if sending}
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
