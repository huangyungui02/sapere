import { goto } from "$app/navigation";
import { page } from "$app/state";
import { Channel, invoke, isTauri } from "@tauri-apps/api/core";
import type { ThoughtChatEvent, ThoughtSearch, ThinkingLevel, Thought } from "#lib/types.js";

export class ThinkingWorkspace {
  sessions = $state.raw<Thought[]>([]);
  activeId = $state<string | null>(null);
  loading = $state(true);
  loaded = $state(false);
  creating = $state(false);
  sendingId = $state<string | null>(null);
  mutating = $state(false);
  pendingMessage = $state<string | null>(null);
  reply = $state("");
  pendingSearches = $state.raw<ThoughtSearch[]>([]);
  draft = $state("");
  error = $state("");
  private drafts = new Map<string | null, string>();
  private errors = new Map<string | null, string>();

  active = $derived(this.sessions.find((session) => session.thought_id === this.activeId) ?? null);
  sending = $derived(this.creating || this.sendingId !== null);
  streaming = $derived(this.creating || (this.sendingId !== null && this.sendingId === this.activeId));
  searching = $derived(this.pendingSearches.some((search) => search.result === null));

  async load() {
    this.loading = true;
    this.error = "";
    try {
      if (!isTauri()) throw "请在 Sapere 桌面应用中使用思考功能。";
      this.sessions = await invoke<Thought[]>("list_thoughts");
      this.loaded = true;
    } catch (error) {
      this.error = String(error);
    } finally {
      this.loading = false;
    }
  }

  select(id: string | null) {
    if (this.activeId === id) return;
    this.drafts.set(this.activeId, this.draft);
    this.activeId = id;
    this.draft = this.drafts.get(id) ?? "";
    if (this.loaded) this.error = this.errors.get(id) ?? "";
  }

  newThought() {
    if (this.creating) return;
    this.select(null);
    this.draft = "";
    this.errors.delete(null);
    if (this.loaded) this.error = "";
  }

  private update(thought: Thought) {
    this.sessions = [
      thought,
      ...this.sessions.filter((item) => item.thought_id !== thought.thought_id),
    ].sort((a, b) => b.updated_at - a.updated_at);
  }

  async rename(id: string, title: string) {
    if (this.mutating || this.sendingId === id) return false;
    this.mutating = true;
    try {
      this.update(await invoke<Thought>("rename_thought", { thoughtId: id, title }));
      return true;
    } finally {
      this.mutating = false;
    }
  }

  async delete(id: string) {
    if (this.mutating || this.sendingId === id) return false;
    this.mutating = true;
    try {
      await invoke("delete_thought", { thoughtId: id });
      this.sessions = this.sessions.filter((item) => item.thought_id !== id);
      if (this.activeId === id) this.newThought();
      this.drafts.delete(id);
      this.errors.delete(id);
      return true;
    } finally {
      this.mutating = false;
    }
  }

  async send(message: string, model: string | null, thinkingLevel: ThinkingLevel | null) {
    if (!this.loaded || this.sending || this.mutating) return;
    let id = this.activeId;
    this.error = "";
    this.errors.delete(id);
    this.pendingMessage = message;
    this.reply = "";
    this.pendingSearches = [];

    try {
      if (id === null) {
        this.creating = true;
        const thought = await invoke<Thought>("create_thought", { message });
        id = thought.thought_id;
        this.update(thought);
        if (this.activeId === null) this.activeId = id;
        this.drafts.delete(null);
        if (page.url.pathname === "/thinking") {
          void goto(`/thinking/${encodeURIComponent(id)}`, { replaceState: true });
        }
      }
      this.sendingId = id;
      this.creating = false;
      const stream = new Channel<ThoughtChatEvent>((event) => {
        if (event.kind === "delta") {
          this.reply += event.delta;
        } else {
          this.reply = "";
          if (event.kind === "searching") {
            this.pendingSearches = [...this.pendingSearches, event.search];
          } else if (event.kind === "search_result") {
            this.pendingSearches = this.pendingSearches.map((search) =>
              search.id === event.id ? { ...search, result: event.result } : search,
            );
          }
        }
      });
      const updated = await invoke<Thought>("chat_thought", {
        thoughtId: id, message, model, thinkingLevel, stream,
      });
      this.update(updated);
    } catch (error) {
      this.errors.set(id, String(error));
      if (this.activeId === id) {
        this.error = String(error);
        this.draft = message;
      } else {
        this.drafts.set(id, message);
      }
    } finally {
      this.creating = false;
      this.sendingId = null;
      this.pendingMessage = null;
      this.reply = "";
      this.pendingSearches = [];
    }
  }
}
