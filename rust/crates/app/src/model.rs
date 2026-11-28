//! Application state shown by both windows: the Rust form of `appState()` and the
//! overlay state in `src/main.ts`.
use std::collections::BTreeMap;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Meeting,
    Transcript,
    History,
    Context,
    Modes,
    Settings,
}

impl Page {
    pub fn title(self) -> &'static str {
        match self {
            Page::Meeting => "Meeting",
            Page::Transcript => "Transcript",
            Page::History => "History",
            Page::Context => "Context library",
            Page::Modes => "Modes",
            Page::Settings => "Settings",
        }
    }
}

/// `OverlayStatus` in `src/types.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Hidden,
    Idle,
    Recording,
    Transcribing,
    Thinking,
    Answer,
    Error,
}

impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Status::Hidden | Status::Idle => "Ready",
            Status::Recording => "Recording",
            Status::Transcribing => "Transcribing",
            Status::Thinking => "Thinking",
            Status::Answer => "Reply",
            Status::Error => "Error",
        }
    }
}

#[derive(Clone, Debug)]
pub struct OverlayState {
    pub status: Status,
    pub text: String,
    pub label: Option<String>,
}

impl Default for OverlayState {
    fn default() -> Self {
        Self { status: Status::Hidden, text: String::new(), label: None }
    }
}

#[derive(Clone, Debug)]
pub struct Turn {
    pub question: String,
    pub answer: String,
}

#[derive(Clone, Debug)]
pub struct ModeInfo {
    pub id: String,
    pub title: String,
    pub group: Option<String>,
    pub description: Option<String>,
    pub instructions: String,
    pub icon: Option<String>,
    pub built_in: bool,
    pub reference_ids: Option<Vec<String>>,
}

#[derive(Clone, Debug)]
pub struct ContextFile {
    pub id: String,
    pub name: String,
    pub size: u64,
    /// ISO date string, as stored by the original (`addedAt`).
    pub added_at: String,
    pub available: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct MeetingItem {
    pub id: String,
    pub title: String,
    pub started_at: i64,
    pub ended_at: i64,
    pub has_notes: bool,
}

#[derive(Clone, Debug)]
pub struct Notice {
    pub text: String,
    pub error: bool,
    pub at: Instant,
}

/// Everything the windows render. The controller is the only writer.
#[derive(Clone, Debug)]
pub struct AppState {
    pub page: Page,
    pub overlay: OverlayState,
    pub overlay_visible: bool,
    pub overlay_opacity: f32,
    pub latest_reply: String,
    pub transcript: String,
    pub busy: bool,
    pub listening: bool,
    pub live: bool,
    pub session_started_at: Option<Instant>,
    pub conversation: Vec<Turn>,
    pub use_screen_context: bool,
    pub chat_active: bool,
    pub configuration_error: String,
    pub screen_share_protection: bool,
    pub stealth: bool,
    pub stealth_available: bool,
    pub settings: BTreeMap<String, String>,
    pub shortcut_defaults: BTreeMap<String, String>,
    pub has_agent_key: bool,
    pub has_stt_key: bool,
    pub languages: Vec<(String, String)>,
    pub displays: Vec<(String, String)>,
    pub modes: Vec<ModeInfo>,
    pub selected_mode: String,
    pub context_files: Vec<ContextFile>,
    pub context_text: String,
    pub meetings: Vec<MeetingItem>,
    pub notice: Option<Notice>,
    /// Result of "Check Windows permissions" (`#permission-status`).
    pub permission_status: Option<String>,
    pub microphone_denied: bool,
    /// Fixed clock text for reference stills; `None` in normal use.
    pub clock_override: Option<String>,
}

impl AppState {
    pub fn setting(&self, key: &str) -> String {
        self.settings.get(key).cloned().unwrap_or_default()
    }

    pub fn clock(&self) -> Option<String> {
        if let Some(text) = &self.clock_override {
            return Some(text.clone());
        }
        let started = self.session_started_at?;
        let elapsed = started.elapsed().as_secs();
        Some(format!("{:02}:{:02}", elapsed / 60, elapsed % 60))
    }

    pub fn active_mode(&self) -> Option<&ModeInfo> {
        self.modes.iter().find(|m| m.id == self.selected_mode).or(self.modes.first())
    }
}
