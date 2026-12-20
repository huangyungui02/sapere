import { invalidate } from "$app/navigation";
import { invoke } from "@tauri-apps/api/core";
import { openReview } from "#lib/review-navigation.js";
import type { ContentChatSource, PointItem, PointStatus } from "#lib/types.js";
import type { LibraryWorkspace, PendingOperation } from "#lib/workspace/workspace.svelte.js";

export const READER_DATA = "sapere:reader";
export type PointFilter = "all" | PointStatus;

export type ReaderAnnotations = {
  summary: string | null;
  points: PointItem[];
  busy: boolean;
  pending: PendingOperation | null;
  onReview: () => void;
  onGenerateSummary: () => Promise<boolean>;
  onExtractPoints: () => Promise<boolean>;
  onAddPoint: (content: string) => Promise<boolean>;
  onSetPointsStatus: (pointIds: string[], status: PointStatus) => Promise<boolean>;
  onDeletePoints: (pointIds: string[]) => Promise<boolean>;
};

export function readerAnnotations(workspace: LibraryWorkspace, source: ContentChatSource, summary: string | null): ReaderAnnotations {
  const points = workspace.points.filter((point) => !point.source_deleted && (
    source.kind === "chapter" ? point.source_kind === "book" && point.source_id === source.book_id && point.chapter_number === source.number
      : source.kind === "podcast" ? point.source_kind === "podcast" && point.source_id === source.episode_id
        : point.source_kind === "video" && point.source_id === source.video_id
  )).sort((a, b) => a.position - b.position);

  return {
    summary,
    points,
    busy: workspace.busy,
    pending: workspace.pending,
    onReview: () => openReview({ source }),
    onGenerateSummary: () => workspace.run({ kind: "generate-summary", message: "正在生成摘要…" }, async () => {
      await invoke<string>("generate_summary", { source });
      await invalidate(READER_DATA);
    }),
    onExtractPoints: () => workspace.run({ kind: "extract-points", message: "正在 AI 提取知识卡片…" }, async () => {
      await invoke("extract_points", { source });
      await workspace.refreshPoints();
    }),
    onAddPoint: (content) => workspace.run({ kind: "add-point", message: "正在保存知识卡片…" }, async () => {
      await invoke("add_point", { source, content });
      await workspace.refreshPoints();
    }),
    onSetPointsStatus: (pointIds, status) => workspace.run({ kind: "set-points-status", message: "正在更新知识卡片…", pointIds }, async () => {
      try {
        for (const pointId of pointIds) {
          const updated = await invoke<PointItem>("update_point_status", { pointId, status });
          workspace.handlePointUpdated(updated);
        }
      } finally {
        await workspace.refreshPoints();
      }
    }),
    onDeletePoints: (pointIds) => workspace.run({ kind: "delete-points", message: "正在删除知识卡片…", pointIds }, async () => {
      try {
        for (const pointId of pointIds) {
          await invoke("delete_point", { pointId });
          workspace.handlePointsChanged({ deleted_ids: [pointId], updated: [] });
        }
      } finally {
        await workspace.refreshPoints();
      }
    }),
  };
}
