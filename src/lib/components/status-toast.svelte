<script lang="ts">
  import { AlertCircle, X } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Spinner } from "#lib/components/ui/spinner/index.js";

  let {
    pending,
    notice,
    onDismissNotice,
  }: {
    pending: string | null;
    notice: string;
    onDismissNotice: () => void;
  } = $props();
</script>

{#if pending || notice}
  <div class="pointer-events-none fixed right-4 bottom-4 z-40 flex max-w-sm flex-col items-end gap-2">
    {#if pending}
      <div
        role="status"
        class="pointer-events-auto flex items-center gap-2.5 rounded-xl border bg-popover/95 px-3.5 py-2.5 text-sm text-popover-foreground shadow-lg backdrop-blur-sm"
      >
        <Spinner class="shrink-0 text-muted-foreground" />
        <span class="wrap-anywhere">{pending}</span>
      </div>
    {/if}

    {#if notice}
      <div
        role="alert"
        class="pointer-events-auto flex items-start gap-2.5 rounded-xl border border-destructive/30 bg-popover/95 px-3.5 py-2.5 text-sm shadow-lg backdrop-blur-sm"
      >
        <AlertCircle size={16} aria-hidden="true" class="mt-0.5 shrink-0 text-destructive" />
        <p class="max-h-32 min-w-0 flex-1 overflow-auto wrap-anywhere whitespace-pre-line text-destructive">
          {notice}
        </p>
        <Button
          type="button"
          variant="ghost"
          size="icon-sm"
          aria-label="关闭提示"
          class="-mt-1 -mr-1.5 shrink-0"
          onclick={onDismissNotice}
        >
          <X aria-hidden="true" />
        </Button>
      </div>
    {/if}
  </div>
{/if}
