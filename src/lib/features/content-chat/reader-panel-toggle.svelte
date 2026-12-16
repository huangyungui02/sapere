<script lang="ts">
  import { PanelRightClose, PanelRightOpen } from "@lucide/svelte";
  import { Button } from "#lib/components/ui/button/index.js";

  let { panelId, expanded, onToggle }: {
    panelId: string;
    expanded: boolean;
    onToggle: () => void;
  } = $props();

  const label = $derived(expanded ? "收起右侧栏" : "展开右侧栏");
  const Icon = $derived(expanded ? PanelRightClose : PanelRightOpen);
</script>

<Button
  variant="ghost"
  size="icon-sm"
  aria-controls={panelId}
  aria-expanded={expanded}
  aria-label={label}
  title={label}
  onclick={onToggle}
>
  <Icon aria-hidden="true" />
</Button>
