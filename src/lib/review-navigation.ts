import { goto } from "$app/navigation";
import { page } from "$app/state";
import type { ContentChatSource } from "#lib/types.js";

export function openReview(options: { pointId?: string; source?: ContentChatSource } = {}) {
  const params = new URLSearchParams();
  if (options.pointId) params.set("point", options.pointId);
  if (options.source) {
    const source = options.source;
    params.set("source", source.kind);
    params.set("id", source.kind === "chapter" ? source.book_id : source.kind === "podcast" ? source.episode_id : source.video_id);
    if (source.kind === "chapter") params.set("chapter", String(source.number));
  }
  void goto(`/review${params.size ? `?${params}` : ""}`, { state: { reviewFrom: page.url.pathname + page.url.search } });
}
