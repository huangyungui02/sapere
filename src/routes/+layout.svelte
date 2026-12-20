<script lang="ts">
  import "./layout.css";
  import { onMount } from "svelte";
  import { beforeNavigate } from "$app/navigation";
  import DeleteConfirmDialog from "./delete-confirm-dialog.svelte";
  import { Toaster } from "#lib/components/ui/sonner/index.js";
  import SettingsDialog from "./settings-dialog.svelte";
  import { LibraryWorkspace } from "#lib/workspace/workspace.svelte.js";
  import { ThinkingWorkspace } from "#lib/workspace/thinking-workspace.svelte.js";
  import { setWorkspaceContext } from "#lib/workspace/workspace-context.js";
  import type { DeleteTarget, PointRetention } from "#lib/types.js";

  let { children } = $props();
  const workspace = new LibraryWorkspace();
  const thinking = new ThinkingWorkspace();
  const themeStorageKey = "sapere-theme";
  let settingsDialogOpen = $state(false);
  let theme = $state("light");
  let systemDark = $state(false);
  let deleteTarget = $state<DeleteTarget | null>(null);
  let onDeleted: (() => void | Promise<void>) | undefined;

  setWorkspaceContext({
    workspace, thinking,
    openSettings: () => (settingsDialogOpen = true),
    requestDelete: (target, callback) => {
      deleteTarget = target;
      onDeleted = callback;
    },
  });

  beforeNavigate(({ cancel, willUnload }) => {
    if (!willUnload && workspace.busy) cancel();
  });

  onMount(() => {
    workspace.init();
    void thinking.load();
    try {
      const savedTheme = localStorage.getItem(themeStorageKey);
      if (savedTheme === "light" || savedTheme === "dark" || savedTheme === "system") {
        theme = savedTheme;
      }
    } catch {
      // The theme can still be changed for this session.
    }

    const colorScheme = window.matchMedia("(prefers-color-scheme: dark)");
    systemDark = colorScheme.matches;
    const updateSystemTheme = (event: MediaQueryListEvent) => {
      systemDark = event.matches;
    };
    colorScheme.addEventListener("change", updateSystemTheme);
    return () => colorScheme.removeEventListener("change", updateSystemTheme);
  });

  $effect(() => {
    document.documentElement.classList.toggle("dark", theme === "dark" || (theme === "system" && systemDark));
  });

  function changeTheme(nextTheme: string) {
    theme = nextTheme;
    try {
      localStorage.setItem(themeStorageKey, nextTheme);
    } catch {
      // Keep the selected theme active for this session.
    }
  }

  async function confirmDelete(target: DeleteTarget, pointRetention: PointRetention) {
    if (workspace.busy) return;
    const callback = onDeleted;
    if (await workspace.deleteTarget(target, pointRetention)) {
      deleteTarget = null;
      onDeleted = undefined;
      try {
        await callback?.();
      } catch (error) {
        workspace.reportError(error);
      }
    }
  }

  function handleWindowContextMenu(event: MouseEvent) {
    if (event.defaultPrevented) return;
    const target = event.target;
    if (
      target instanceof HTMLInputElement ||
      target instanceof HTMLTextAreaElement ||
      (target instanceof HTMLElement && target.isContentEditable)
    ) {
      return;
    }
    if (window.getSelection()?.toString().trim()) return;
    event.preventDefault();
  }
</script>

<svelte:window oncontextmenu={handleWindowContextMenu} />

<main class="flex h-dvh min-w-0 flex-col overflow-hidden bg-background">
  {@render children()}
</main>

<SettingsDialog
  bind:open={settingsDialogOpen}
  {theme}
  onThemeChange={changeTheme}
  settings={workspace.settings}
  busy={workspace.busy}
  saving={workspace.pending?.kind === "save-key"}
  clearing={workspace.pending?.kind === "clear-key"}
  onSave={(apiKey) => workspace.saveApiKey(apiKey)}
  onClear={() => workspace.saveApiKey("")}
/>

<DeleteConfirmDialog
  bind:target={deleteTarget}
  busy={workspace.busy}
  deleting={workspace.pending?.kind === "delete-source"}
  onConfirm={(target, pointRetention) => void confirmDelete(target, pointRetention)}
/>

<Toaster theme={theme === "dark" || (theme === "system" && systemDark) ? "dark" : "light"} richColors closeButton duration={6000} containerAriaLabel="通知" closeButtonAriaLabel="关闭通知" />
