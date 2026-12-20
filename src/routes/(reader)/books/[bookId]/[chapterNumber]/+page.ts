import { error } from "@sveltejs/kit";
import type { PageLoad } from "./$types";
export const load: PageLoad = async ({ parent, params }) => {
  const { book } = await parent();
  const chapter = book.chapters.findIndex((chapter) => String(chapter.number) === params.chapterNumber);
  if (chapter < 0) error(404, "找不到这个章节。");
  return { book, chapter };
};
