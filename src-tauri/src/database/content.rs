use surrealdb::types::{RecordId, SurrealValue};

use crate::podcast::TranscriptSegment;

use super::{Library, database_error, points::now_millis};

#[derive(SurrealValue)]
#[surreal(crate = "surrealdb::types")]
pub(super) struct Content {
    pub(super) id: RecordId,
    pub(super) title: String,
    pub(super) number: u32,
    pub(super) markdown: Option<String>,
    pub(super) transcript: Option<Vec<TranscriptSegment>>,
    pub(super) summary: Option<String>,
    pub(super) points: Vec<String>,
}

impl Library {
    pub(super) async fn contents(
        &self,
        source: RecordId,
        number: Option<u32>,
    ) -> Result<Vec<Content>, String> {
        self.db
            .query(
                "SELECT id, title, number, markdown, transcript, summary,
                    (SELECT VALUE content FROM point WHERE content_id = $parent.id ORDER BY position) AS points
                 FROM content WHERE source = $source AND ($number = NONE OR number = $number)
                 ORDER BY number;",
            )
            .bind(("source", source))
            .bind(("number", number))
            .await
            .and_then(|mut response| response.take(0))
            .map_err(database_error)
    }

    pub(super) async fn save_content_analysis(
        &self,
        record: RecordId,
        summary: String,
        points: &[String],
    ) -> Result<(), String> {
        let _access = self.access.lock().await;
        self.db
            .query(
                "BEGIN;
                 LET $updated = UPDATE $record SET summary = $summary
                     WHERE summary = NONE RETURN VALUE id;
                 IF array::len($updated) = 0 { THROW '原文已删除或已完成提炼。'; };
                 FOR $position IN array::range(0, array::len($points)) {
                     CREATE type::record('point', <string> rand::uuid()) SET
                         content_id = $record,
                         content = $points[$position],
                         position = $position,
                         status = 'inbox',
                         created_at = $created_at,
                         messages = [] RETURN NONE;
                 };
                 COMMIT;",
            )
            .bind(("record", record))
            .bind(("summary", summary))
            .bind(("points", points.to_vec()))
            .bind(("created_at", now_millis()))
            .await
            .and_then(|response| response.check())
            .map_err(database_error)?;
        Ok(())
    }

    // Callers hold the library lock while removing a source and any associated files.
    pub(super) async fn delete_content_source(&self, source: RecordId) -> Result<(), String> {
        self.db
            .query(
                "BEGIN;
                 LET $contents = SELECT VALUE id FROM content WHERE source = $source;
                 DELETE point WHERE content_id IN $contents RETURN NONE;
                 DELETE content WHERE source = $source RETURN NONE;
                 DELETE $source RETURN NONE;
                 COMMIT;",
            )
            .bind(("source", source))
            .await
            .and_then(|response| response.check())
            .map_err(database_error)?;
        Ok(())
    }
}
