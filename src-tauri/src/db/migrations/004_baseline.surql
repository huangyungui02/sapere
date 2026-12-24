DEFINE TABLE IF NOT EXISTS book;
DEFINE TABLE IF NOT EXISTS chapter;
DEFINE TABLE IF NOT EXISTS podcast;
DEFINE TABLE IF NOT EXISTS episode;
DEFINE TABLE IF NOT EXISTS youtube_channel;
DEFINE TABLE IF NOT EXISTS youtube_video;
DEFINE TABLE IF NOT EXISTS point;
DEFINE TABLE IF NOT EXISTS setting;

DEFINE FIELD IF NOT EXISTS book ON chapter TYPE record<book>;
DEFINE FIELD IF NOT EXISTS podcast ON episode TYPE record<podcast>;
DEFINE FIELD IF NOT EXISTS avatar_url ON youtube_channel TYPE option<string>;
DEFINE FIELD OVERWRITE channel_ref ON youtube_video TYPE record<youtube_channel>;
DEFINE FIELD OVERWRITE source ON point TYPE option<record<chapter | episode>>;
DEFINE FIELD IF NOT EXISTS merged_into ON point TYPE option<record<point>>;

DEFINE INDEX IF NOT EXISTS chapter_book_number ON chapter FIELDS book, number UNIQUE;
DEFINE INDEX IF NOT EXISTS episode_podcast ON episode FIELDS podcast;
DEFINE INDEX IF NOT EXISTS youtube_video_channel ON youtube_video FIELDS channel_ref;
DEFINE INDEX IF NOT EXISTS point_source_position ON point FIELDS source, position UNIQUE;
DEFINE INDEX IF NOT EXISTS point_status ON point FIELDS status;
DEFINE INDEX IF NOT EXISTS point_merged_into ON point FIELDS merged_into;
DEFINE INDEX IF NOT EXISTS point_embedding_hnsw ON point FIELDS embedding HNSW DIMENSION 768 DIST COSINE TYPE F32;
