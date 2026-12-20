import { createContext } from "svelte";
import type { DeleteTarget } from "#lib/types.js";
import type { LibraryWorkspace } from "./workspace.svelte.js";
import type { ThinkingWorkspace } from "./thinking-workspace.svelte.js";

export const [getWorkspaceContext, setWorkspaceContext] = createContext<{
  workspace: LibraryWorkspace;
  thinking: ThinkingWorkspace;
  openSettings: () => void;
  requestDelete: (target: DeleteTarget, onDeleted?: () => void | Promise<void>) => void;
}>();
