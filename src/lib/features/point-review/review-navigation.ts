import { goto } from "$app/navigation";
import { page } from "$app/state";
import type { ContentChatSource, PointItem } from "#lib/types.js";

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

export function inReviewScope(point: PointItem, params: Pick<URLSearchParams, "get">) {
  const source = params.get("source");
  const id = params.get("id");
  if (!source) return true;
  if (point.source_deleted || point.source_id !== id) return false;
  if (source === "chapter") return point.source_kind === "book" && String(point.chapter_number) === params.get("chapter");
  return point.source_kind === source;
}

export function reviewPointIds(points: PointItem[], params: Pick<URLSearchParams, "get">) {
  const byId = new Map(points.map((point) => [point.point_id, point]));
  const ids = new Set<string>();
  for (const point of points) {
    if (!inReviewScope(point, params)) continue;
    let current: PointItem | undefined = point;
    while (current && !ids.has(current.point_id)) {
      ids.add(current.point_id);
      current = current.merged_into ? byId.get(current.merged_into) : undefined;
    }
  }
  return ids;
}
