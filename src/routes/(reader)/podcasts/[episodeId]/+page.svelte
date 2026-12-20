<script lang="ts">
  import { invalidate } from "$app/navigation";
  import { Channel, invoke } from "@tauri-apps/api/core";
  import { getWorkspaceContext } from "#lib/workspace/workspace-context.js";
  import type { PodcastExtractProgress, PodcastItem } from "#lib/types.js";
  import PodcastEpisode from "./podcast-episode.svelte";
  import { readerAnnotations, READER_DATA } from "../../reader-annotations.js";
  import type { PageProps } from "./$types";

  let { data }: PageProps = $props();
  const { workspace } = getWorkspaceContext();
  const episode = $derived(data.episode);
  const annotations = $derived(readerAnnotations(workspace, { kind: "podcast", episode_id: episode.episode_id }, episode.summary));

  async function extractTranscript() {
    const episodeId = episode.episode_id;
    await workspace.run({ kind: "extract-transcript", message: "正在准备提取文字稿…" }, async (updateProgress) => {
      const progress = new Channel<PodcastExtractProgress>((update) => {
        if (update.stage === "downloading") {
          const downloaded = (update.bytes / 1_000_000).toFixed(1);
          const size = update.total ? `${downloaded} / ${(update.total / 1_000_000).toFixed(1)} MB` : `${downloaded} MB`;
          updateProgress(`正在下载播客音频… ${size}`);
        } else if (update.stage === "splitting") {
          updateProgress(`正在切分音频（已切分 ${update.chunks} 段）…`);
        } else if (update.stage === "transcribing") {
          updateProgress(`正在转录播客（已完成 ${update.completed}/${update.total} 段）…`);
        }
      });
      try {
        await invoke<PodcastItem>("extract_podcast", { episodeId, progress });
      } catch (error) {
        await invalidate(READER_DATA).catch(() => {});
        throw error;
      }
      await invalidate(READER_DATA);
    });
  }
</script>

{#key episode.episode_id}
  <PodcastEpisode {episode} models={workspace.geminiModels} loading={workspace.busy} {annotations} onExtractTranscript={extractTranscript} />
{/key}
