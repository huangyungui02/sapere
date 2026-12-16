<script lang="ts">
  import { Eye, EyeOff } from "@lucide/svelte";
  import * as Dialog from "#lib/components/ui/dialog/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import type { SettingsView } from "#lib/types.js";

  let {
    open = $bindable(false),
    settings,
    busy,
    onSave,
    onClear,
  }: {
    open: boolean;
    settings: SettingsView | null;
    busy: boolean;
    onSave: (apiKey: string) => Promise<void>;
    onClear: () => Promise<void>;
  } = $props();

  let apiKeyInput = $state("");
  let showApiKey = $state(false);
  let feedback = $state("");

  async function handleSubmit(event: SubmitEvent) {
    event.preventDefault();
    const key = apiKeyInput.trim();
    if (!key || busy) return;
    feedback = "";
    await onSave(key);
    apiKeyInput = "";
    showApiKey = false;
    feedback = "已保存 Gemini API Key。";
  }

  async function handleClear() {
    if (busy) return;
    feedback = "";
    await onClear();
    apiKeyInput = "";
    feedback = "已清除已保存的 Gemini API Key。";
  }
</script>

<Dialog.Root
  bind:open
  onOpenChange={(next) => {
    if (next) feedback = "";
  }}
>
  <Dialog.Content class="sm:max-w-md">
    <Dialog.Header>
      <Dialog.Title>设置</Dialog.Title>
      <Dialog.Description>
        配置 Gemini API Key 以启用 EPUB AI 选章、章节提炼、播客转录与 AI 对话。
      </Dialog.Description>
    </Dialog.Header>

    <form onsubmit={handleSubmit} class="flex flex-col gap-4">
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

        <div class="relative">
          <Input
            id="gemini-api-key"
            type={showApiKey ? "text" : "password"}
            placeholder={settings?.has_saved_gemini_api_key ? "输入新的 API Key 以覆盖…" : "输入 Gemini API Key（AIza…）"}
            bind:value={apiKeyInput}
            disabled={busy}
            autocomplete="off"
            class="pr-9"
          />
          <Button
            type="button"
            variant="ghost"
            size="icon-sm"
            aria-label={showApiKey ? "隐藏 API Key" : "显示 API Key"}
            class="absolute top-1/2 right-1 -translate-y-1/2"
            onclick={() => (showApiKey = !showApiKey)}
          >
            {#if showApiKey}
              <EyeOff aria-hidden="true" />
            {:else}
              <Eye aria-hidden="true" />
            {/if}
          </Button>
        </div>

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
              清除已保存
            </Button>
          {/if}
        </div>
        <div class="flex items-center justify-end gap-2">
          <Button type="button" variant="ghost" onclick={() => (open = false)}>关闭</Button>
          <Button type="submit" disabled={busy || !apiKeyInput.trim()}>保存</Button>
        </div>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
