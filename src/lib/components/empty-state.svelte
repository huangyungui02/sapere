<script lang="ts">
  import type { LucideIcon } from "@lucide/svelte";
  import type { Snippet } from "svelte";
  import * as Empty from "#lib/components/ui/empty/index.js";

  let { icon: Icon, title, description, class: className, children }: {
    icon?: LucideIcon;
    title: string;
    description?: string;
    class?: string;
    children?: Snippet;
  } = $props();
</script>

<Empty.Root class={className}>
  <Empty.Header>
    {#if Icon}
      <Empty.Media variant="icon"><Icon aria-hidden="true" /></Empty.Media>
    {/if}
    <Empty.Title>{title}</Empty.Title>
    {#if description}<Empty.Description>{description}</Empty.Description>{/if}
  </Empty.Header>
  {#if children}
    <Empty.Content class="flex-row flex-wrap justify-center gap-2">
      {@render children()}
    </Empty.Content>
  {/if}
</Empty.Root>
