export type ChapterAnalysis = {
  is_substantive: boolean;
  points: string[];
  summary: string;
};

export type Chapter = {
  number: number;
  title: string;
  markdown: string;
  analysis: ChapterAnalysis | null;
};

export type Book = {
  book_id: string;
  title: string;
  authors: string[];
};

export type BookPreview = Book & {
  directory: string;
  chapters: Chapter[];
  summary: string | null;
  text_characters: number | null;
  ai_chapter_plan: boolean | null;
};

export type PodcastAnalysis = {
  points: string[];
  summary: string;
};

export type TranscriptSegment = {
  start_secs: number;
  text: string;
};

export type PodcastItem = {
  episode_id: string;
  title: string;
  author: string | null;
  show_title: string | null;
  description: string | null;
  audio_url: string | null;
  transcript: TranscriptSegment[] | null;
  analysis: PodcastAnalysis | null;
};

export type PodcastExtractProgress =
  | { stage: "downloading"; bytes: number; total: number | null }
  | { stage: "splitting"; chunks: number }
  | { stage: "transcribing"; completed: number; total: number }
  | { stage: "analyzing" };

export type SettingsView = {
  has_saved_gemini_api_key: boolean;
  masked_gemini_api_key: string | null;
  has_env_gemini_api_key: boolean;
};
