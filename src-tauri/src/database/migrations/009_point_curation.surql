REMOVE FIELD IF EXISTS status ON point;
UPDATE point SET status = IF status = 'useful' {
    'curated'
} ELSE IF status = 'skipped' {
    'uncurated'
} ELSE {
    'pending'
} RETURN NONE;
UPDATE point UNSET topic WHERE status != 'curated' RETURN NONE;
DEFINE FIELD status ON point TYPE 'pending' | 'curated' | 'uncurated' DEFAULT 'pending';
