use crate::transcript::TranscriptSegment;

pub(in crate::ai) struct TimedText {
    pub text: String,
    pub timings: Vec<Timing>,
}

pub(in crate::ai) struct Timing {
    pub start_index: usize,
    pub end_index: usize,
    pub start: f64,
    pub end: f64,
}

pub(in crate::ai) fn segment_transcript(
    texts: Vec<TimedText>,
) -> Result<Vec<TranscriptSegment>, String> {
    let mut segments = Vec::new();
    for content in texts {
        if content.text.trim().is_empty() {
            continue;
        }
        let mut words = Vec::new();
        for timing in content.timings {
            let Timing {
                start_index,
                end_index,
                start,
                end,
            } = timing;
            if !start.is_finite()
                || !end.is_finite()
                || start < 0.0
                || end > u32::MAX as f64
                || start > end
                || start_index >= end_index
                || content.text.get(start_index..end_index).is_none()
            {
                continue;
            }
            if words.last().is_some_and(|previous: &Timing| {
                previous.end_index > start_index || previous.start > start || previous.end > end
            }) {
                continue;
            }
            words.push(timing);
        }
        let first = words.first().ok_or("转录模型未返回有效的词级时间戳。")?;
        let mut paragraph_start = first.start;
        let mut paragraph_index = 0;
        for pair in words.windows(2) {
            let previous = &pair[0];
            let next = &pair[1];
            let duration = next.start - paragraph_start;
            let pause = next.start - previous.end;
            let preceding_text = content.text[previous.start_index..next.start_index].trim_end();
            let sentence_end =
                preceding_text.ends_with(['。', '！', '？', '!', '?', '.', '；', ';']);
            let clause_end = preceding_text.ends_with(['，', '、', ',', ':', '：']);
            if (pause >= 2.5 && duration >= 10.0)
                || (duration >= 25.0 && sentence_end)
                || (duration >= 45.0 && (clause_end || pause >= 0.5))
                || duration >= 60.0
            {
                segments.push(TranscriptSegment {
                    start_secs: paragraph_start as u32,
                    text: content.text[paragraph_index..next.start_index]
                        .trim()
                        .to_owned(),
                });
                paragraph_index = next.start_index;
                paragraph_start = next.start;
            }
        }
        segments.push(TranscriptSegment {
            start_secs: paragraph_start as u32,
            text: content.text[paragraph_index..].trim().to_owned(),
        });
    }
    if segments.is_empty() {
        return Err("转录模型返回了空的转录结果。".into());
    }
    if segments
        .windows(2)
        .any(|pair| pair[0].start_secs > pair[1].start_secs)
    {
        return Err("转录模型返回了顺序异常的转录时间戳。".into());
    }
    Ok(segments)
}
