REMOVE INDEX IF EXISTS youtube_video_channel ON youtube_video;
REMOVE FIELD IF EXISTS channel ON youtube_video;
UPDATE youtube_video SET channel = channel_ref RETURN NONE;
REMOVE FIELD IF EXISTS channel_ref ON youtube_video;
UPDATE youtube_video UNSET channel_ref RETURN NONE;
DEFINE FIELD channel ON youtube_video TYPE record<youtube_channel>;

REMOVE FIELD IF EXISTS video_id ON youtube_video;
REMOVE FIELD IF EXISTS channel_id ON youtube_channel;
REMOVE FIELD IF EXISTS book_id ON book;
REMOVE FIELD IF EXISTS text_characters ON book;
REMOVE FIELD IF EXISTS podcast_id ON podcast;
REMOVE FIELD IF EXISTS episode_id ON episode;
REMOVE FIELD IF EXISTS merge_position ON point;

UPDATE youtube_video UNSET video_id RETURN NONE;
UPDATE youtube_channel UNSET channel_id RETURN NONE;
UPDATE book UNSET book_id, text_characters RETURN NONE;
UPDATE podcast UNSET podcast_id RETURN NONE;
UPDATE episode UNSET episode_id RETURN NONE;
UPDATE point UNSET merge_position RETURN NONE;

DEFINE INDEX youtube_video_channel ON youtube_video FIELDS channel CONCURRENTLY;
