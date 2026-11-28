//! In-memory log of the last requests, served at `GET /__requests` for end-to-end checks.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::{Map, Value};

/// How many requests `GET /__requests` keeps.
pub const LOG_CAPACITY: usize = 50;

/// Longest text excerpt stored per message or form field.
pub const EXCERPT_CHARS: usize = 200;

/// One API request as seen by the mock. Never holds the bearer token or image data.
#[derive(Debug, Clone, Serialize)]
pub struct RecordedRequest {
    pub id: u64,
    /// RFC 3339 UTC time the request arrived.
    pub timestamp: String,
    pub timestamp_ms: u64,
    pub method: String,
    pub path: String,
    pub status: u16,
    /// `"bearer"`, `"missing"` or `"invalid"`.
    pub auth: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub image_count: usize,
    /// Chat: `{stream, reasoning_effort, messages: [...], question, reply_kind, finish_reason}`.
    /// Transcription: `{fields: {...}, file: {...}, text}`.
    pub summary: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl RecordedRequest {
    pub fn new(method: &str, path: &str) -> Self {
        let timestamp_ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        Self {
            id: 0,
            timestamp: rfc3339(timestamp_ms),
            timestamp_ms,
            method: method.to_string(),
            path: path.to_string(),
            status: 200,
            auth: "missing",
            model: None,
            image_count: 0,
            summary: Value::Object(Map::new()),
            error: None,
        }
    }

    /// Sets `summary[key] = value`.
    pub fn note(&mut self, key: &str, value: impl Into<Value>) {
        if let Value::Object(map) = &mut self.summary {
            map.insert(key.to_string(), value.into());
        }
    }
}

/// Ring buffer of the last [`LOG_CAPACITY`] requests, oldest first.
#[derive(Default)]
pub struct RequestLog {
    inner: Mutex<LogInner>,
}

#[derive(Default)]
struct LogInner {
    next_id: u64,
    entries: VecDeque<RecordedRequest>,
}

impl RequestLog {
    pub fn push(&self, mut record: RecordedRequest) {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.next_id += 1;
        record.id = inner.next_id;
        if inner.entries.len() == LOG_CAPACITY {
            inner.entries.pop_front();
        }
        inner.entries.push_back(record);
    }

    pub fn snapshot(&self) -> Vec<RecordedRequest> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        inner.entries.iter().cloned().collect()
    }

    /// Removes every entry and returns how many there were. Ids keep increasing.
    pub fn clear(&self) -> usize {
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let count = inner.entries.len();
        inner.entries.clear();
        count
    }
}

/// First [`EXCERPT_CHARS`] characters of `text`, with `…` when cut.
pub fn excerpt(text: &str) -> String {
    truncate_chars(text, EXCERPT_CHARS)
}

pub fn truncate_chars(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((cut, _)) => format!("{}…", &text[..cut]),
        None => text.to_string(),
    }
}

/// Formats Unix milliseconds as `YYYY-MM-DDTHH:MM:SS.mmmZ`.
pub fn rfc3339(ms: u64) -> String {
    let secs = ms / 1000;
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (year, month, day) = civil_from_days(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60,
        ms % 1000
    )
}

/// Days since 1970-01-01 to a proleptic Gregorian date (Howard Hinnant's algorithm).
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_rfc3339() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(rfc3339(951_782_400_000), "2000-02-29T00:00:00.000Z");
        assert_eq!(rfc3339(1_795_858_205_123), "2026-11-28T09:30:05.123Z");
    }

    #[test]
    fn keeps_the_last_fifty() {
        let log = RequestLog::default();
        for i in 0..60 {
            log.push(RecordedRequest::new("POST", &format!("/{i}")));
        }
        let entries = log.snapshot();
        assert_eq!(entries.len(), LOG_CAPACITY);
        assert_eq!(entries[0].path, "/10");
        assert_eq!(entries[49].path, "/59");
        assert_eq!(entries[49].id, 60);
        assert_eq!(log.clear(), 50);
        assert!(log.snapshot().is_empty());
    }

    #[test]
    fn excerpts_on_char_boundaries() {
        assert_eq!(truncate_chars("héllo", 2), "hé…");
        assert_eq!(truncate_chars("hi", 5), "hi");
    }
}
