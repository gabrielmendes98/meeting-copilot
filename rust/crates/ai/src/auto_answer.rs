//! When a pause in a meeting looks like a question to answer (`src/auto-answer.ts`).
//!
//! The regular expressions are the original's. JavaScript's `\b` is ASCII, and its `\s`
//! differs from Rust's in U+0085 and U+FEFF, so both are spelled out.

use std::sync::LazyLock;

use regex::Regex;

use crate::js;

/// JavaScript `\s`, for use inside a character class.
const WS: &str = r"\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";

fn regex(pattern: &str) -> Regex {
    Regex::new(&pattern.replace(r"\b", r"(?-u:\b)").replace("{ws}", WS)).expect("auto-answer pattern")
}

/// Recognizers may render a listening cue as a question ("Right?") or split it across words.
static ACKNOWLEDGMENT: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)^(?:(?:m+|u+h+)[{ws}-]*h+[mu]+h*|m+|h+m+|o+h+|ooh+|ah+|right|all right|great|good|okay|ok|yeah|yep|yes|sure|exactly|got it|i see|makes sense|go on|please continue|certo|aham|entendi|sim|ótimo|legal|beleza)\b[{ws}.,;:!?？…—–-]*",
    )
});

/// An unfinished sentence.
static INCOMPLETE: LazyLock<Regex> =
    LazyLock::new(|| regex(r"(?i)(?:\.{2,}|…|\b(?:if|and|because|the|with|when|se|porque|que))[{ws}]*[?.!]?$"));

static ENDS_WITH_QUESTION_MARK: LazyLock<Regex> = LazyLock::new(|| regex(r"[?？][{ws}]*$"));

static INTERVIEW_OPENING: LazyLock<Regex> = LazyLock::new(|| {
    regex(
        r"(?i)(?:^|[.!?][{ws}]+)(?:how|why|what|where|when|which|can you|could you|would you|tell (?:me|us)|walk (?:me|us) through|describe|explain|design|implement|como|qual|quais|por que|conte|descreva|explique)[{ws}]+[^{ws}]",
    )
});

/// Whether the text is nothing but listening cues.
pub fn is_acknowledgment(text: &str) -> bool {
    let mut remaining = js::trim(text);
    if remaining.is_empty() {
        return false;
    }
    while !remaining.is_empty() {
        let Some(cue) = ACKNOWLEDGMENT.find(remaining) else { return false };
        remaining = &remaining[cue.end()..];
    }
    true
}

/// Transcription punctuation varies by engine, so common unpunctuated interview prompts
/// count too.
pub fn is_interview_prompt(text: &str) -> bool {
    let value = js::trim(text);
    if value.is_empty() || is_acknowledgment(value) || INCOMPLETE.is_match(value) {
        return false;
    }
    ENDS_WITH_QUESTION_MARK.is_match(value) || INTERVIEW_OPENING.is_match(value)
}

/// How long the meeting must be quiet before a reply (`new QuietTurn(1200)`).
pub const QUIET: std::time::Duration = std::time::Duration::from_millis(1200);

/// The shortest time between two activity reports, as in `native/audio-capture/main.swift`.
pub const ACTIVITY_INTERVAL: std::time::Duration = std::time::Duration::from_millis(150);

/// Whether a piece of captured audio is loud enough to be someone speaking: every eighth
/// sample, root mean square above 180 of 32,768.
pub fn audible(samples: &[f32]) -> bool {
    let picked = samples.iter().step_by(8).map(|s| f64::from(*s) * 32_768.0);
    let count = samples.len().div_ceil(8) as f64;
    picked.map(|amplitude| amplitude * amplitude).sum::<f64>() > 180.0 * 180.0 * count
}

/// The revision counter of `QuietTurn`: renewed activity, or a cancel, makes the work that
/// started for an earlier pause stale. The caller owns the timer.
#[derive(Debug, Default)]
pub struct QuietTurn {
    revision: u64,
}

impl QuietTurn {
    pub fn cancel(&mut self) {
        self.revision += 1;
    }

    /// Cancels earlier turns and returns the new turn's revision.
    pub fn activity(&mut self) -> u64 {
        self.cancel();
        self.revision
    }

    pub fn is_current(&self, revision: u64) -> bool {
        self.revision == revision
    }
}
