import { READER_DATA } from "../../reader-annotations.js";
import { invoke } from "@tauri-apps/api/core";
import { error } from "@sveltejs/kit";
import type { YoutubeVideo } from "#lib/types.js";
import type { PageLoad } from "./$types";
export const load: PageLoad = async ({ params, depends }) => {
  depends(READER_DATA);
  try {
    return { video: await invoke<YoutubeVideo>("open_youtube_video", { videoId: params.videoId }) };
  } catch (cause) { error(404, String(cause)); }
};
