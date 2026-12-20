<script lang="ts">
  import { Eye, EyeOff } from "@lucide/svelte";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import * as Select from "#lib/components/ui/select/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import * as InputGroup from "#lib/components/ui/input-group/index.js";
  import { Separator } from "#lib/components/ui/separator/index.js";
  import type { SettingsView } from "#lib/types.js";

  const themes = [
    { value: "light", label: "浅色" },
    { value: "dark", label: "夜间模式" },
    { value: "system", label: "跟随系统" },
  ];

  let {
    open = $bindable(false),
    theme,
    onThemeChange,
    settings,
    busy,
    saving,
    clearing,
    onSave,
    onClear,
  }: {
    open: boolean;
    theme: string;
    onThemeChange: (theme: string) => void;
    settings: SettingsView | null;
    busy: boolean;
    saving: boolean;
    clearing: boolean;
    onSave: (apiKey: string) => Promise<boolean>;
    onClear: () => Promise<boolean>;
  } = $props();

  let apiKeyInput = $state("");
  let showApiKey = $state(false);
  let feedback = $state("");

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    const key = apiKeyInput.trim();
    if (!key || busy) return;
    feedback = "";
    if (!(await onSave(key))) return;
    apiKeyInput = "";
    showApiKey = false;
    feedback = "已保存 Gemini API Key。";
  }

  async function handleClear() {
    if (busy) return;
    feedback = "";
    if (!(await onClear())) return;
    apiKeyInput = "";
    showApiKey = false;
    feedback = "已清除已保存的 Gemini API Key。";
  }
</script>

<Dialog.Root
  bind:open
  onOpenChange={(next) => {
    if (next) feedback = "";
  }}
>
  <Dialog.Content class="max-h-[calc(100dvh-2rem)] overflow-y-auto sm:max-w-lg" showCloseButton={!saving && !clearing} escapeKeydownBehavior={saving || clearing ? "ignore" : "close"} interactOutsideBehavior={saving || clearing ? "ignore" : "close"}>
    <Dialog.Header>
      <Dialog.Title>设置</Dialog.Title>
      <Dialog.Description class="sr-only">调整外观和模型配置</Dialog.Description>
    </Dialog.Header>

    <section aria-labelledby="appearance-settings-title" class="flex flex-wrap items-center justify-between gap-3">
      <h2 id="appearance-settings-title" class="text-sm font-semibold">外观</h2>
      <Select.Root type="single" items={themes} value={theme} onValueChange={onThemeChange}>
        <Select.Trigger class="min-w-32" aria-labelledby="appearance-settings-title">
          <Select.Value />
        </Select.Trigger>
        <Select.Content>
          <Select.Group>
            {#each themes as { value, label } (value)}
              <Select.Item {value} {label}>{label}</Select.Item>
            {/each}
          </Select.Group>
        </Select.Content>
      </Select.Root>
    </section>

    <Separator />

    <form onsubmit={handleSubmit} aria-labelledby="model-settings-title" class="flex flex-col gap-4">
      <h2 id="model-settings-title" class="text-sm font-semibold">模型配置</h2>
      <dl class="flex flex-wrap items-center justify-between gap-2">
        <dt class="text-sm font-medium">模型提供商</dt>
        <dd>Gemini</dd>
      </dl>
      <div class="flex flex-col gap-2">
        <div class="flex flex-wrap items-baseline justify-between gap-2">
          <label for="gemini-api-key" class="text-sm font-medium">Gemini API Key</label>
          <span class="text-xs text-muted-foreground">
            {#if settings?.has_saved_gemini_api_key}
              已保存：{settings.masked_gemini_api_key}
            {:else if settings?.has_env_gemini_api_key}
              使用环境变量 GEMINI_API_KEY
            {:else}
              未配置
            {/if}
          </span>
        </div>

        <InputGroup.Root>
          <InputGroup.Input
            id="gemini-api-key"
            type={showApiKey ? "text" : "password"}
            placeholder={settings?.has_saved_gemini_api_key ? "输入新的 API Key 以覆盖…" : "输入 Gemini API Key（AIza…）"}
            bind:value={apiKeyInput}
            disabled={busy}
            autocomplete="off"
          />
          <InputGroup.Addon align="inline-end">
            <InputGroup.Button
              type="button"
              size="icon-xs"
              aria-label={showApiKey ? "隐藏 API Key" : "显示 API Key"}
              onclick={() => (showApiKey = !showApiKey)}
            >
              {#if showApiKey}
                <EyeOff aria-hidden="true" />
              {:else}
                <Eye aria-hidden="true" />
              {/if}
            </InputGroup.Button>
          </InputGroup.Addon>
        </InputGroup.Root>

        {#if settings?.has_saved_gemini_api_key && settings?.has_env_gemini_api_key}
          <p class="text-xs text-muted-foreground">应用内保存的密钥优先于环境变量生效。</p>
        {/if}
        {#if feedback}
          <p role="status" class="text-xs text-muted-foreground">{feedback}</p>
        {/if}
      </div>

      <Dialog.Footer class="gap-2 sm:justify-between">
        <div>
          {#if settings?.has_saved_gemini_api_key}
            <Button type="button" variant="outline" disabled={busy} onclick={handleClear}>
              {#if clearing}<Spinner data-icon="inline-start" /> 正在清除{:else}清除已保存{/if}
            </Button>
          {/if}
        </div>
        <div class="flex items-center justify-end gap-2">
          <Button type="button" variant="ghost" disabled={saving || clearing} onclick={() => (open = false)}>关闭</Button>
          <Button type="submit" disabled={busy || !apiKeyInput.trim()}>
            {#if saving}<Spinner data-icon="inline-start" /> 正在保存{:else}保存 API Key{/if}
          </Button>
        </div>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
