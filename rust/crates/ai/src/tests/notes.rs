//! `generateMeetingNotes`: bounded sections, then a combining request.

use std::sync::Mutex;

use futures_util::future::BoxFuture;
use tokio_util::sync::CancellationToken;

use crate::notes::meeting_notes;
use crate::prompts::{COMBINE_NOTES_PROMPT, NOTES_PROMPT, response_language};
use crate::request::AgentRequest;
use crate::service::AgentProvider;

#[derive(Default)]
struct Recorder {
    requests: Mutex<Vec<AgentRequest>>,
    fail: bool,
}

impl AgentProvider for Recorder {
    fn answer<'a>(
        &'a self,
        request: &'a AgentRequest,
        _on_text: &'a mut (dyn FnMut(&str) + Send),
        _cancel: CancellationToken,
    ) -> BoxFuture<'a, Result<String, String>> {
        Box::pin(async move {
            let mut requests = self.requests.lock().unwrap();
            requests.push(request.clone());
            if self.fail {
                return Err("offline".into());
            }
            Ok(format!("## Notes {}\n- \"A\"", requests.len()))
        })
    }
}

#[tokio::test]
async fn short_meetings_need_one_request() {
    let provider = Recorder::default();
    let notes = meeting_notes(&provider, "Kept after stop", "English").await.unwrap();
    assert_eq!(notes, "## Notes 1\n- \"A\"");
    let requests = provider.requests.lock().unwrap();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].instructions, format!("{NOTES_PROMPT}{}", response_language("English")));
    assert_eq!(requests[0].text.as_deref(), Some("{\"transcript\":\"Kept after stop\"}"));
    assert!(requests[0].images.is_empty());
}

#[tokio::test]
async fn empty_transcripts_make_no_request() {
    let provider = Recorder::default();
    assert_eq!(meeting_notes(&provider, "", "English").await.unwrap(), "");
    assert!(provider.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn long_meetings_are_summarized_in_60000_unit_sections_then_combined() {
    let provider = Recorder::default();
    // Node: 'c'.repeat(59999) + '😀' + 'd' splits into sections of 60,000 and 2 code
    // units, cutting the emoji in half.
    let transcript = format!("{}\u{1f600}d", "c".repeat(59_999));
    let notes = meeting_notes(&provider, &transcript, "German").await.unwrap();
    assert_eq!(notes, "## Notes 3\n- \"A\"");
    let requests = provider.requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].text.as_deref().unwrap(), format!("{{\"transcript\":\"{}\\ud83d\"}}", "c".repeat(59_999)));
    assert_eq!(requests[1].text.as_deref().unwrap(), "{\"transcript\":\"\\ude00d\"}");
    assert_eq!(requests[2].instructions, format!("{COMBINE_NOTES_PROMPT}{}", response_language("German")));
    // Node: JSON.stringify({ notes }) for the two section answers.
    assert_eq!(
        requests[2].text.as_deref().unwrap(),
        "{\"notes\":[\"## Notes 1\\n- \\\"A\\\"\",\"## Notes 2\\n- \\\"A\\\"\"]}"
    );
}

#[tokio::test]
async fn a_failed_section_fails_the_notes() {
    let provider = Recorder { fail: true, ..Recorder::default() };
    assert_eq!(meeting_notes(&provider, "text", "English").await.unwrap_err(), "offline");
}
