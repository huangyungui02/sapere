DEFINE TABLE topic SCHEMAFULL;
DEFINE FIELD name ON topic TYPE string ASSERT string::len($value) > 0 AND $value != '全部' AND $value != '其他';
DEFINE FIELD created_at ON topic TYPE int;
DEFINE FIELD vector_sum ON topic TYPE array<float, 768>;
DEFINE FIELD vector_count ON topic TYPE int ASSERT $value >= 0;
DEFINE INDEX topic_name ON topic FIELDS name UNIQUE;

DEFINE FIELD topic ON point TYPE option<record<topic>>;
DEFINE INDEX point_topic ON point FIELDS topic;

DEFINE TABLE classification_state SCHEMAFULL;
DEFINE FIELD revision ON classification_state TYPE int;
DEFINE FIELD classified_revision ON classification_state TYPE option<int>;
DEFINE FIELD algorithm_version ON classification_state TYPE option<int>;
CREATE classification_state:topics SET revision = 0;
