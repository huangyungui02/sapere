import { createContext } from "svelte";
import type { DeleteTarget } from "#lib/components/delete-confirm-dialog.svelte";
import type { LibraryWorkspace } from "./workspace.svelte.js";
import type { ThinkingWorkspace } from "#lib/features/thinking/thinking-workspace.svelte.js";

export const [getWorkspaceContext, setWorkspaceContext] = createContext<{
  workspace: LibraryWorkspace;
  thinking: ThinkingWorkspace;
  openSettings: () => void;
  requestDelete: (target: DeleteTarget) => void;
  openLinkDialog: (source: "podcast" | "youtube") => void;
  triggerImportEpub: () => void;
}>();
