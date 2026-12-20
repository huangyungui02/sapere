import { error, redirect } from "@sveltejs/kit";
import type { PageLoad } from "./$types";
export const load: PageLoad = async ({ parent, params }) => {
  const { book } = await parent();
  const chapter = book.chapters[0];
  if (!chapter) error(404, "这本书没有章节。");
  redirect(307, `/books/${encodeURIComponent(params.bookId)}/${chapter.number}`);
};
