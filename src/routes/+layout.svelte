<script lang="ts">
  import "./layout.css";
  import { onMount } from "svelte";
  import { beforeNavigate } from "$app/navigation";
  import AddLinkDialog from "#lib/components/add-link-dialog.svelte";
  import DeleteConfirmDialog, { type DeleteTarget } from "#lib/components/delete-confirm-dialog.svelte";
  import StatusToast from "#lib/components/status-toast.svelte";
  import SettingsDialog from "#lib/features/settings/settings-dialog.svelte";
  import { LibraryWorkspace } from "#lib/features/library/workspace.svelte.js";
  import { ThinkingWorkspace } from "#lib/features/thinking/thinking-workspace.svelte.js";
  import { setWorkspaceContext } from "#lib/features/library/workspace-context.js";
  import type { PointRetention } from "#lib/types.js";

  let { children } = $props();
  const workspace = new LibraryWorkspace();
  const thinking = new ThinkingWorkspace();
  const themeStorageKey = "sapere-theme";
  let linkDialogOpen = $state(false);
  let linkSource = $state<"podcast" | "youtube">("podcast");
  let settingsDialogOpen = $state(false);
  let theme = $state("light");
  let systemDark = $state(false);
  let deleteTarget = $state<DeleteTarget | null>(null);
  let epubPicker: HTMLInputElement;

  setWorkspaceContext({
    workspace, thinking,
    openSettings: () => (settingsDialogOpen = true),
    requestDelete: (target) => (deleteTarget = target),
    openLinkDialog, triggerImportEpub,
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

  function openLinkDialog(source: "podcast" | "youtube") {
    linkSource = source;
    linkDialogOpen = true;
  }

  function triggerImportEpub() {
    if (!workspace.busy) epubPicker.click();
  }

  async function chooseEpub(event: Event) {
    const picker = event.currentTarget as HTMLInputElement;
    const file = picker.files?.[0];
    picker.value = "";
    if (!file) return;
    await workspace.importEpub(file);
  }

  async function confirmDelete(target: DeleteTarget, pointRetention: PointRetention) {
    if (workspace.busy) return;
    deleteTarget = null;
    await workspace.confirmDeleteTarget(target, pointRetention);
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
  <input bind:this={epubPicker} type="file" accept=".epub,application/epub+zip" hidden disabled={workspace.busy} onchange={chooseEpub} />
  {@render children()}
</main>

<AddLinkDialog
  bind:open={linkDialogOpen}
  source={linkSource}
  busy={workspace.busy}
  onSubmit={(url) =>
    linkSource === "youtube" ? workspace.loadYoutube({ url }) : workspace.loadPodcast({ url })}
/>

<SettingsDialog
  bind:open={settingsDialogOpen}
  {theme}
  onThemeChange={changeTheme}
  settings={workspace.settings}
  busy={workspace.busy}
  onSave={(apiKey) => workspace.saveApiKey(apiKey)}
  onClear={() => workspace.saveApiKey("")}
/>

<DeleteConfirmDialog
  bind:target={deleteTarget}
  busy={workspace.busy}
  onConfirm={(target, pointRetention) => void confirmDelete(target, pointRetention)}
/>

<StatusToast
  pending={workspace.pending}
  notice={workspace.notice}
  onDismissNotice={() => (workspace.notice = "")}
/>
