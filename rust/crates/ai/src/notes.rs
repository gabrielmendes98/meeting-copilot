//! `generateMeetingNotes` (`src/agent.ts:127`): long meetings are summarized in bounded
//! sections, then the sections are combined.

use tokio_util::sync::CancellationToken;

use crate::js;
use crate::prompts::{COMBINE_NOTES_PROMPT, NOTES_PROMPT, response_language};
use crate::request::AgentRequest;
use crate::service::AgentProvider;

/// Section size in UTF-16 code units (`/[\s\S]{1,60000}/g`).
pub const NOTES_SECTION_UNITS: usize = 60_000;

/// Markdown meeting notes for `transcript`, written in `language` (the output language
/// name). An empty transcript gives empty notes without a request.
pub async fn meeting_notes<P>(provider: &P, transcript: &str, language: &str) -> Result<String, String>
where
    P: AgentProvider + ?Sized,
{
    let units: Vec<u16> = transcript.encode_utf16().collect();
    let mut notes = Vec::new();
    for section in units.chunks(NOTES_SECTION_UNITS) {
        let mut text = String::from("{\"transcript\":");
        js::write_json_units(section, &mut text);
        text.push('}');
        let request = AgentRequest {
            instructions: format!("{NOTES_PROMPT}{}", response_language(language)),
            text: Some(text),
            images: Vec::new(),
        };
        notes.push(provider.answer(&request, &mut |_| {}, CancellationToken::new()).await?);
    }
    if notes.len() <= 1 {
        return Ok(notes.pop().unwrap_or_default());
    }
    let mut text = String::from("{\"notes\":[");
    for (index, note) in notes.iter().enumerate() {
        if index > 0 {
            text.push(',');
        }
        js::write_json_str(note, &mut text);
    }
    text.push_str("]}");
    let request = AgentRequest {
        instructions: format!("{COMBINE_NOTES_PROMPT}{}", response_language(language)),
        text: Some(text),
        images: Vec::new(),
    };
    provider.answer(&request, &mut |_| {}, CancellationToken::new()).await
}
