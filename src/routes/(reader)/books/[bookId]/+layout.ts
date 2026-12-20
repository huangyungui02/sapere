import { READER_DATA } from "../../reader-annotations.js";
import { invoke } from "@tauri-apps/api/core";
import { error } from "@sveltejs/kit";
import type { BookPreview } from "#lib/types.js";
import type { LayoutLoad } from "./$types";
export const load: LayoutLoad = async ({ params, depends }) => {
  depends(READER_DATA);
  try {
    return { book: await invoke<BookPreview>("open_book", { bookId: params.bookId }) };
  } catch (cause) { error(404, String(cause)); }
};
