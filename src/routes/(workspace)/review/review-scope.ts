import type { PointItem } from "#lib/types.js";

function inReviewScope(point: PointItem, params: Pick<URLSearchParams, "get">) {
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
