<script lang="ts">
  import { ArrowLeft, Settings, Trash2 } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { ReaderNavigation } from "./reader-navigation.js";

  let {
    navigation,
    reviewMode,
    busy,
    inert = false,
    onGoHome,
    onOpenSettings,
  }: {
    navigation: ReaderNavigation | null;
    reviewMode: boolean;
    busy: boolean;
    inert?: boolean;
    onGoHome: () => void;
    onOpenSettings: () => void;
  } = $props();

  const removal = $derived(!reviewMode
    ? navigation?.items.find((item) => item.id === navigation?.activeId)?.removal
    : undefined);
</script>

<div class="flex shrink-0 flex-col gap-1.5 border-b bg-sidebar px-3 py-2 md:hidden" {inert}>
  <div class="flex items-center justify-between gap-2">
    <Button variant="ghost" size="sm" disabled={busy} onclick={onGoHome}>
      <ArrowLeft data-icon="inline-start" aria-hidden="true" />
      资料库
    </Button>
    <Button
      variant="ghost"
      size="icon-sm"
      aria-label="设置"
      title="设置"
      onclick={onOpenSettings}
    >
      <Settings aria-hidden="true" />
    </Button>
  </div>

  {#if navigation}
    <nav aria-label={navigation.title} class="flex min-w-0 flex-col gap-1 px-1 pb-1">
      <span class="truncate text-xs font-semibold" title={navigation.title}>{navigation.title}</span>
      <div class="flex items-center gap-1">
        <select
          aria-label={navigation.selectionLabel}
          class="h-8 min-w-0 flex-1 truncate rounded-md border border-input bg-background px-2 text-sm focus-visible:outline-2 focus-visible:outline-ring"
          value={reviewMode ? "" : navigation.activeId}
          disabled={busy && navigation.kind !== "book"}
          onchange={(event) => {
            const id = event.currentTarget.value;
            navigation?.items.find((item) => item.id === id)?.select();
          }}
        >
          {#if reviewMode}
            <option value="" disabled>{navigation.selectionLabel}</option>
          {/if}
          {#each navigation.items as item (item.id)}
            <option value={item.id}>{item.title}</option>
          {/each}
        </select>
        {#if removal}
          <Button variant="ghost" size="icon-sm" disabled={busy} aria-label={removal.label} title={removal.label} onclick={removal.request}>
            <Trash2 aria-hidden="true" />
          </Button>
        {/if}
      </div>
    </nav>
  {/if}
</div>
