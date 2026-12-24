<script lang="ts">
  import { Eye, EyeOff } from "@lucide/svelte";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";
  import * as InputGroup from "#lib/components/ui/input-group/index.js";
  import type { ModelProvider } from "#lib/types.js";
  import type { LibraryWorkspace } from "#lib/workspace/workspace.svelte.js";

  let { provider, workspace }: { provider: ModelProvider; workspace: LibraryWorkspace } = $props();

  const name = $derived(provider === "gemini" ? "Google Gemini" : "阿里云百炼");
  const saved = $derived(provider === "gemini" ? workspace.settings?.has_saved_gemini_api_key : workspace.settings?.has_saved_bailian_api_key);
  const masked = $derived(provider === "gemini" ? workspace.settings?.masked_gemini_api_key : workspace.settings?.masked_bailian_api_key);
  const hasEnv = $derived(provider === "gemini" ? workspace.settings?.has_env_gemini_api_key : workspace.settings?.has_env_bailian_api_key);
  const savedBaseUrl = $derived(workspace.settings?.bailian_base_url ?? "");
  let key = $state("");
  let showKey = $state(false);
  let baseUrl = $state<string | null>(null);
  let testing = $state(false);
  let feedback = $state("");
  const activeBaseUrl = $derived(baseUrl ?? savedBaseUrl);
  const providerChanged = $derived(provider === "bailian" && activeBaseUrl.trim() !== savedBaseUrl);
  const disabled = $derived(workspace.busy || workspace.savingModels || testing);

  async function save(clear = false) {
    feedback = "";
    const nextKey = clear ? "" : key.trim() || null;
    if (await workspace.saveProvider(provider, nextKey, provider === "bailian" ? activeBaseUrl : null)) {
      key = "";
      baseUrl = null;
      showKey = false;
      feedback = "已保存";
    }
  }

  async function testConnection() {
    testing = true;
    feedback = "";
    try {
      feedback = await workspace.verifyProvider(provider) ? "连接成功" : "连接失败";
    } finally {
      testing = false;
    }
  }
</script>

<section class="flex flex-col gap-3">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <h3 class="text-sm font-medium">{name}</h3>
    <span class="text-xs text-muted-foreground">
      {#if saved}已保存 {masked}{:else if hasEnv}使用环境变量{:else}未配置{/if}
    </span>
  </div>
  {#if provider === "bailian"}
    <div class="flex flex-col gap-2">
      <label for="bailian-base-url" class="text-sm text-muted-foreground">Base URL</label>
      <Input id="bailian-base-url" type="url" value={activeBaseUrl} oninput={(event) => (baseUrl = event.currentTarget.value)} placeholder="https://dashscope.aliyuncs.com/compatible-mode/v1" {disabled} />
    </div>
  {/if}
  <InputGroup.Root>
    <InputGroup.Input aria-label={name + " API Key"} type={showKey ? "text" : "password"} placeholder={saved ? "输入新的 API Key 以覆盖" : "输入 API Key"} bind:value={key} {disabled} autocomplete="off" />
    <InputGroup.Addon align="inline-end">
      <InputGroup.Button type="button" size="icon-xs" aria-label={showKey ? "隐藏 API Key" : "显示 API Key"} onclick={() => (showKey = !showKey)}>
        {#if showKey}<EyeOff aria-hidden="true" />{:else}<Eye aria-hidden="true" />{/if}
      </InputGroup.Button>
    </InputGroup.Addon>
  </InputGroup.Root>
  <div class="flex flex-wrap items-center gap-2">
    <Button type="button" size="sm" variant="outline" disabled={disabled || (!key.trim() && !providerChanged)} onclick={() => void save()}>保存</Button>
    <Button type="button" size="sm" variant="outline" disabled={disabled || (!saved && !hasEnv) || !!key.trim() || providerChanged} onclick={() => void testConnection()}>
      {#if testing}<Spinner data-icon="inline-start" /> 正在测试{:else}测试连接{/if}
    </Button>
    {#if saved}
      <Button type="button" size="sm" variant="ghost" {disabled} onclick={() => void save(true)}>清除密钥</Button>
    {/if}
    {#if feedback}<span role="status" class="text-xs text-muted-foreground">{feedback}</span>{/if}
  </div>
</section>
