import { READER_DATA } from "../../reader-annotations.js";
import { invoke } from "@tauri-apps/api/core";
import { error } from "@sveltejs/kit";
import type { PodcastItem } from "#lib/types.js";
import type { PageLoad } from "./$types";
export const load: PageLoad = async ({ params, depends }) => {
  depends(READER_DATA);
  try {
    return { episode: await invoke<PodcastItem>("open_episode", { episodeId: params.episodeId }) };
  } catch (cause) { error(404, String(cause)); }
};
