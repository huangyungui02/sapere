<script lang="ts">
  import { ArrowLeft, Settings, Sparkles, Trash2 } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import * as ContextMenu from "#lib/components/ui/context-menu/index.js";
  import type { SettingsView } from "#lib/types.js";
  import type { ReaderNavigation } from "./reader-navigation.js";

  let {
    navigation,
    reviewActive,
    settings,
    busy,
    inert = false,
    onGoHome,
    onOpenSettings,
  }: {
    navigation: ReaderNavigation | null;
    reviewActive: boolean;
    settings: SettingsView | null;
    busy: boolean;
    inert?: boolean;
    onGoHome: () => void;
    onOpenSettings: () => void;
  } = $props();

  let failedImage = $state<string | null>(null);

  const hasGeminiKey = $derived(
    Boolean(settings?.has_saved_gemini_api_key || settings?.has_env_gemini_api_key),
  );
</script>

<aside
  class="hidden min-h-0 min-w-0 flex-col border-r border-sidebar-border bg-sidebar text-sidebar-foreground md:flex"
  aria-label="侧边导航"
  {inert}
>
  <div class="flex shrink-0 flex-col gap-1 border-b border-sidebar-border p-2.5">
    <Button
      variant="ghost"
      class="w-full justify-start"
      disabled={busy}
      onclick={onGoHome}
    >
      <ArrowLeft data-icon="inline-start" aria-hidden="true" />
      资料库
    </Button>
  </div>

  {#if navigation}
    <div class="flex shrink-0 items-center gap-2.5 px-4 py-3">
      {#if navigation.image && navigation.image !== failedImage}
        <img
          src={navigation.image}
          alt=""
          class={[
            "shrink-0 rounded-md",
            navigation.kind === "book" ? "h-12 w-8 object-contain" : "size-8 object-cover",
          ]}
          onerror={(event) => (failedImage = event.currentTarget.getAttribute("src"))}
        />
      {/if}
      <div class="min-w-0 flex-1">
        <h2 id="reader-navigation-title" class="truncate text-sm font-semibold" title={navigation.title}>
          {navigation.title}
        </h2>
        {#if navigation.subtitle}
          <p class="truncate text-xs text-muted-foreground" title={navigation.subtitle}>{navigation.subtitle}</p>
        {/if}
      </div>
      <span class="shrink-0 text-xs tabular-nums text-muted-foreground">{navigation.count}</span>
    </div>
    <nav
      class="min-h-0 flex-1 overflow-y-auto overscroll-contain px-2.5 pb-3"
      aria-labelledby="reader-navigation-title"
    >
      <ul class="flex flex-col gap-1">
        {#each navigation.items as item (item.id)}
          {@const selected = !reviewActive && item.id === navigation.activeId}
          <li>
            {#snippet itemButton()}
              <Button
                variant={selected ? "secondary" : "ghost"}
                class="h-auto w-full justify-start py-2 text-left whitespace-normal"
                aria-current={selected ? "true" : undefined}
                disabled={busy && navigation.kind !== "book"}
                title={item.title}
                onclick={item.select}
              >
                {#if item.overview}<Sparkles data-icon="inline-start" aria-hidden="true" />{/if}
                <span class="line-clamp-2 wrap-anywhere">{item.title}</span>
              </Button>
            {/snippet}

            {#if item.removal}
              <ContextMenu.Root>
                <ContextMenu.Trigger class="block w-full">
                  {@render itemButton()}
                </ContextMenu.Trigger>
                <ContextMenu.Content>
                  <ContextMenu.Item variant="destructive" disabled={busy} onSelect={item.removal.request}>
                    <Trash2 aria-hidden="true" />
                    {item.removal.label}
                  </ContextMenu.Item>
                </ContextMenu.Content>
              </ContextMenu.Root>
            {:else}
              {@render itemButton()}
            {/if}
          </li>
        {/each}
      </ul>
    </nav>
  {:else}
    <div class="flex-1"></div>
  {/if}

  <div class="shrink-0 border-t border-sidebar-border p-2.5">
    <Button
      variant="ghost"
      size="sm"
      class="w-full justify-between text-muted-foreground hover:text-foreground"
      onclick={onOpenSettings}
    >
      <span class="flex items-center gap-2">
        <Settings size={15} aria-hidden="true" />
        设置
      </span>
      <span class="text-xs font-normal text-muted-foreground">
        {hasGeminiKey ? "Gemini 已配置" : "未配置"}
      </span>
    </Button>
  </div>
</aside>
