<script lang="ts">
  import { invalidate } from "$app/navigation";
  import { invoke } from "@tauri-apps/api/core";
  import { getWorkspaceContext } from "#lib/workspace/workspace-context.js";
  import type { YoutubeVideo } from "#lib/types.js";
  import YoutubeVideoDetail from "./youtube-video.svelte";
  import { readerAnnotations, READER_DATA } from "../../reader-annotations.js";
  import type { PageProps } from "./$types";

  let { data }: PageProps = $props();
  const { workspace } = getWorkspaceContext();
  const video = $derived(data.video);
  const annotations = $derived(readerAnnotations(workspace, { kind: "video", video_id: video.video_id }, video.summary));

  async function play(videoId: string) {
    let url: string | null = null;
    await workspace.run({ kind: "load-player", message: "正在加载 YouTube 播放器…" }, async () => {
      url = await invoke<string>("youtube_player_url", { videoId });
    });
    return url;
  }

  async function extractTranscript(videoId: string) {
    await workspace.run({ kind: "extract-transcript", message: "正在读取 YouTube 文字稿…" }, async () => {
      await invoke<YoutubeVideo>("extract_youtube_transcript", { videoId });
      await invalidate(READER_DATA);
    });
  }
</script>

{#key video.video_id}
  <YoutubeVideoDetail {video} models={workspace.geminiModels} busy={workspace.busy} {annotations} onPlay={play} onExtractTranscript={extractTranscript} />
{/key}
