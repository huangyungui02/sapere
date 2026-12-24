export type Chapter = {
  number: number;
  title: string;
  markdown: string;
  summary: string | null;
};

export type Book = {
  book_id: string;
  title: string;
  authors: string[];
  cover_path: string | null;
};

export type BookPreview = Omit<Book, "cover_path"> & {
  directory: string;
  chapters: Chapter[];
};

export type TranscriptSegment = {
  start_secs: number;
  text: string;
};

export type PodcastMetadata = {
  podcast_id: string;
  title: string;
  author: string | null;
  description: string | null;
  cover_url: string | null;
};

export type EpisodeListItem = {
  episode_id: string;
  title: string;
  published_at: string | null;
};

export type PodcastItem = EpisodeListItem & {
  author: string | null;
  description: string | null;
  cover_url: string | null;
  audio_url: string;
  show: PodcastMetadata;
  episodes: EpisodeListItem[];
  transcript: TranscriptSegment[] | null;
  summary: string | null;
};

export type PodcastExtractProgress =
  | { stage: "downloading"; bytes: number; total: number | null }
  | { stage: "uploading" }
  | { stage: "transcribing" };

export type SettingsView = {
  has_saved_gemini_api_key: boolean;
  masked_gemini_api_key: string | null;
  has_env_gemini_api_key: boolean;
  has_saved_bailian_api_key: boolean;
  masked_bailian_api_key: string | null;
  has_env_bailian_api_key: boolean;
  bailian_base_url: string;
  text_models: ChatModelInfo[];
  embedding_models: string[];
  transcription_models: string[];
  models: ModelPreferences;
  point_count: number;
};

export type ModelPreferences = {
  text_model: string;
  text_thinking: ThinkingLevel;
  chat_model: string;
  chat_thinking: ThinkingLevel;
  embedding_model: string;
  transcription_model: string;
};

export type EmbeddingProgress = {
  completed: number;
  total: number;
  committing: boolean;
};

export type ModelProvider = "gemini" | "bailian";

export type PointStatus = "pending" | "curated" | "uncurated";
export type DeleteTarget = { kind: "book" | "podcast" | "episode" | "youtube"; id: string; title: string };
export type PointRetention = "keep_all" | "keep_curated" | "delete_all";
export type MergedPointDeletion = "restore" | "delete_all";

export type PointMessage = {
  role: "user" | "assistant";
  content: string;
  created_at: number;
};

export type PointItem = {
  point_id: string;
  source_kind: "book" | "podcast" | "video" | "merged";
  source_id: string;
  source_deleted: boolean;
  chapter_number: number | null;
  source_title: string;
  source_subtitle: string | null;
  source_creator: string | null;
  content: string;
  status: PointStatus;
  merged_into: string | null;
  topic_id: string | null;
  position: number;
  created_at: number;
  reviewed_at: number | null;
  messages: PointMessage[];
};

export type Topic = {
  topic_id: string;
  name: string;
  member_count: number;
};

export type ClassificationResult = {
  new_topics: number;
  classified_points: number;
  other_points: number;
  up_to_date: boolean;
};

export type PointChanges = {
  deleted_ids: string[];
  updated: PointItem[];
};

export type SimilarPoint = {
  point_id: string;
  similarity: number;
};

export type PointSource =
  | { kind: "deleted" }
  | { kind: "merged"; points: { point_id: string; content: string }[] }
  | {
      kind: "book_chapter";
      book_id: string;
      book_title: string;
      authors: string[];
      directory: string;
      chapter_number: number;
      chapter_title: string;
      markdown: string;
    }
  | {
      kind: "video";
      video_id: string;
      title: string;
      channel: string;
      transcript: TranscriptSegment[];
    }
  | {
      kind: "podcast";
      episode_id: string;
      title: string;
      show_title: string | null;
      author: string | null;
      transcript: TranscriptSegment[];
    };

export type ThinkingLevel = "minimal" | "low" | "medium" | "high" | "xhigh";

export type ChatModelInfo = {
  id: string;
  display_name: string;
  thinking_levels: ThinkingLevel[];
  default_thinking: ThinkingLevel | null;
};

export type PointChatDelta = {
  delta: string;
};

export type ThoughtChatEvent =
  | { kind: "delta"; delta: string }
  | { kind: "searching"; search: ThoughtSearch }
  | { kind: "search_result"; id: string; result: ThoughtSearchResult }
  | { kind: "thinking" };

export type KnowledgeMatch = Pick<PointItem,
  "point_id" | "content" | "source_kind" | "source_title" | "source_subtitle" |
  "source_creator" | "source_deleted" | "chapter_number"
> & { source_id: string | null; similarity: number };

export type ThoughtSearchResult =
  | { kind: "matches"; points: KnowledgeMatch[] }
  | { kind: "error"; message: string }
  | { kind: "text"; text: string };

export type ThoughtSearch = {
  id: string;
  query: string;
  result: ThoughtSearchResult | null;
};

export type YoutubeVideo = {
  video_id: string;
  title: string;
  channel: string;
  channel_id: string;
  channel_avatar_url: string | null;
  description: string;
  transcript: TranscriptSegment[] | null;
  summary: string | null;
};

export type ContentChatSource =
  | { kind: "chapter"; book_id: string; number: number }
  | { kind: "podcast"; episode_id: string }
  | { kind: "video"; video_id: string };

export type Thought = {
  thought_id: string;
  title: string;
  messages: PointMessage[];
  searches: ThoughtSearch[][];
  updated_at: number;
};
