import { invoke } from "@tauri-apps/api/core";
import { error } from "@sveltejs/kit";
import type { BookPreview } from "#lib/types.js";
import type { LayoutLoad } from "./$types";
export const load: LayoutLoad = async ({ params }) => {
  try {
    return { book: await invoke<BookPreview>("open_book", { bookId: params.bookId }) };
  } catch (cause) { error(404, String(cause)); }
};
