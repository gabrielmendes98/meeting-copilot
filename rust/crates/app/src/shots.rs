//! Reference-still harness: `meeting-copilot --shot S01 --out file.png` renders a fixed
//! state (the same data as `cook/refsrc/*/mock.js`), captures the window and exits.
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::model::*;

static ACTIVE: AtomicBool = AtomicBool::new(false);

pub fn active() -> bool {
    ACTIVE.load(Ordering::Relaxed)
}

pub struct ShotArgs {
    pub id: String,
    pub out: String,
}

pub fn parse_args() -> Option<ShotArgs> {
    let args: Vec<String> = std::env::args().collect();
    let id = args.iter().position(|a| a == "--shot").and_then(|i| args.get(i + 1)).cloned()?;
    let out = args.iter().position(|a| a == "--out").and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| format!("{id}.png"));
    ACTIVE.store(true, Ordering::Relaxed);
    Some(ShotArgs { id, out })
}

pub enum ShotWindow {
    Workspace,
    Overlay { transcript_open: bool },
}

/// Extra per-shot view setup: main-area scroll (px) and an open overlay menu.
pub fn scroll_for(id: &str) -> f32 {
    if id == "S11" { 1150. } else { 0. }
}

pub fn more_open_for(id: &str) -> bool {
    id == "S12"
}

pub fn defaults() -> BTreeMap<String, String> {
    [
        ("AGENT_PROVIDER", "openai"),
        ("AGENT_MODEL", "gpt-6.2-sol"),
        ("OVERLAY_OPACITY", "100"),
        ("MEETING_AUDIO_LANGUAGE", "en-US"),
        ("OUTPUT_LANGUAGE", "en-US"),
        ("AUDIO_SOURCE", "system"),
        ("OVERLAY_DISPLAY", "primary"),
        ("AUTO_ANSWER", "off"),
        ("AUTO_LAUNCH", "off"),
        ("STT_PROVIDER", "openai"),
        ("HOTKEY", "CommandOrControl+Shift+\\"),
        ("SCREENSHOT_HOTKEY", "Alt+Shift+Space"),
        ("FULL_SCREENSHOT_HOTKEY", "Alt+Ctrl+Space"),
        ("STEALTH_HOTKEY", "Alt+Shift+S"),
        ("OVERLAY_TOGGLE_HOTKEY", "CommandOrControl+\\"),
        ("OVERLAY_LEFT_HOTKEY", "CommandOrControl+Left"),
        ("OVERLAY_RIGHT_HOTKEY", "CommandOrControl+Right"),
        ("OVERLAY_UP_HOTKEY", "CommandOrControl+Up"),
        ("OVERLAY_DOWN_HOTKEY", "CommandOrControl+Down"),
        ("OVERLAY_SCROLL_UP_HOTKEY", "CommandOrControl+Shift+Up"),
        ("OVERLAY_SCROLL_DOWN_HOTKEY", "CommandOrControl+Shift+Down"),
        ("OVERLAY_OPACITY_DOWN_HOTKEY", "Alt+Shift+-"),
        ("OVERLAY_OPACITY_UP_HOTKEY", "Alt+Shift+="),
        ("OVERLAY_RESET_HOTKEY", "Alt+Shift+0"),
        ("SCREEN_ASSIST_HOTKEY", "CommandOrControl+Enter"),
        ("IMPROVE_SOLUTION_HOTKEY", "Alt+Shift+I"),
        ("CLEAR_CHAT_HOTKEY", "CommandOrControl+R"),
        ("SETTINGS_HOTKEY", "CommandOrControl+,"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

pub fn languages() -> Vec<(String, String)> {
    [
        ("en-US", "English"),
        ("pt-BR", "Portuguese (Brazil)"),
        ("es-ES", "Spanish"),
        ("fr-FR", "French"),
        ("de-DE", "German"),
        ("it-IT", "Italian"),
        ("ja-JP", "Japanese"),
        ("ko-KR", "Korean"),
        ("zh-CN", "Mandarin Chinese"),
    ]
    .into_iter()
    .map(|(a, b)| (a.to_string(), b.to_string()))
    .collect()
}

fn mode(id: &str, title: &str, group: Option<&str>, description: &str) -> ModeInfo {
    ModeInfo {
        id: id.into(),
        title: title.into(),
        group: group.map(Into::into),
        description: Some(description.into()),
        instructions: description.into(),
        icon: Some(if id == "general" { "▤" } else { "◇" }.into()),
        built_in: true,
        reference_ids: Some(vec![]),
    }
}

pub fn base_state() -> AppState {
    let settings = defaults();
    AppState {
        page: Page::Meeting,
        overlay: OverlayState::default(),
        overlay_visible: false,
        overlay_opacity: 1.0,
        latest_reply: String::new(),
        transcript: String::new(),
        busy: false,
        listening: false,
        live: true,
        session_started_at: None,
        conversation: vec![],
        use_screen_context: false,
        chat_active: false,
        configuration_error: String::new(),
        screen_share_protection: false,
        stealth: false,
        stealth_available: true,
        shortcut_defaults: settings.iter().filter(|(k, _)| k.ends_with("HOTKEY")).map(|(k, v)| (k.clone(), v.clone())).collect(),
        settings,
        has_agent_key: true,
        has_stt_key: true,
        languages: languages(),
        displays: vec![("1".into(), "Built-in Display".into())],
        modes: vec![
            mode("general", "General", None, "Everyday assistance grounded in the conversation and the screen context you share."),
            mode("interview", "Interview", Some("Looking for work"), "Broad interview support for behavioral, technical, role-fit, and follow-up questions."),
            mode("coding-interview", "Coding Interview", Some("Looking for work"), "Problem clarification, algorithms, complexity, code review, and test cases."),
            mode("sales", "Sales", None, "Buyer discovery, grounded objection handling, and mutually useful next steps."),
            mode("team-meet", "Team Meet", None, "Team alignment, decisions, blockers, responsibilities, and follow-through."),
        ],
        selected_mode: "general".into(),
        context_files: vec![],
        context_text: String::new(),
        meetings: vec![],
        notice: None,
        permission_status: None,
        microphone_denied: false,
        clock_override: None,
    }
}

const REPLY: &str = "Lead with the rollback: the 2.4 release stays paused until the payment retries pass in staging.\n\nOpen items: Priya owns the retry fix by Thursday; Marco confirms the incident timeline with support.";
const TRANSCRIPT: &str = "Okay, let's get started. The main thing today is the 2.4 release and the payment retry issue we saw on Tuesday.\n\nPriya, can you walk us through where the fix is? Sure, the retry logic double-charges when the gateway times out, so I have a patch in review and I'd like to test it in staging tomorrow.";
const CODE: &str = "**Two Sum** — return the indices of the two numbers that add up to `target`. Each input has exactly one solution.\n\nUse a hash map from value to index and check the complement in one pass.\n\n```python\ndef two_sum(nums, target):\n    seen = {}\n    for i, n in enumerate(nums):\n        if target - n in seen:\n            return [seen[target - n], i]\n        seen[n] = i\n```\n\n- **Time:** O(n), one pass over `nums`.\n- **Space:** O(n) for the map.\n\nEdge case: `[3, 3]` with target 6 returns `[0, 1]`.";
const SHORT_TRANSCRIPT: &str = "Okay, let's get started. The main thing today is the 2.4 release and the payment retry issue we saw on Tuesday. Priya, can you walk us through where the fix is?";

/// State and window for each shot in `cook/SHOTS.md`.
pub fn shot(id: &str) -> (AppState, ShotWindow) {
    let mut s = base_state();
    let window = match id {
        "S02" => {
            s.listening = true;
            s.session_started_at = Some(Instant::now() - Duration::from_secs(754));
            s.clock_override = Some("12:37".into());
            s.transcript = TRANSCRIPT.into();
            s.latest_reply = REPLY.into();
            s.overlay = OverlayState { status: Status::Answer, text: REPLY.into(), label: None };
            s.conversation = vec![Turn { question: "What should I say about the release?".into(), answer: REPLY.into() }];
            ShotWindow::Workspace
        }
        "S03" => {
            s.page = Page::Settings;
            ShotWindow::Workspace
        }
        "S07" => {
            s.page = Page::Transcript;
            s.listening = true;
            s.session_started_at = Some(Instant::now() - Duration::from_secs(754));
            s.transcript = TRANSCRIPT.into();
            ShotWindow::Workspace
        }
        "S08" => {
            s.page = Page::History;
            let at = |iso: &str| chrono::NaiveDateTime::parse_from_str(iso, "%Y-%m-%dT%H:%M").map(|d| d.and_local_timezone(chrono::Local).unwrap().timestamp_millis()).unwrap_or(0);
            s.meetings = vec![
                MeetingItem { id: "a1".into(), title: "Weekly product sync".into(), started_at: at("2026-11-27T10:00"), ended_at: at("2026-11-27T10:42"), has_notes: true },
                MeetingItem { id: "a2".into(), title: "Payment retry incident review".into(), started_at: at("2026-11-26T15:30"), ended_at: at("2026-11-26T15:58"), has_notes: true },
                MeetingItem { id: "a3".into(), title: "Meeting · Nov 24, 2026, 9:05 AM".into(), started_at: at("2026-11-24T09:05"), ended_at: at("2026-11-24T09:17"), has_notes: false },
            ];
            ShotWindow::Workspace
        }
        "S09" => {
            s.page = Page::Context;
            s.context_files = vec![
                ContextFile { id: "f1".into(), name: "Q4 launch plan.pdf".into(), size: 248000, added_at: "2026-11-25T09:00:00.000Z".into(), available: true, error: None },
                ContextFile { id: "f2".into(), name: "retry-service.ts".into(), size: 6100, added_at: "2026-11-26T09:00:00.000Z".into(), available: true, error: None },
            ];
            s.context_text = "Project Falcon ships the new checkout on Friday. Priya owns payments; Marco owns support comms.".into();
            ShotWindow::Workspace
        }
        "S10" => {
            s.page = Page::Modes;
            s.modes = full_modes();
            ShotWindow::Workspace
        }
        "S11" => {
            s.page = Page::Settings;
            ShotWindow::Workspace
        }
        "S14" => {
            s.configuration_error = "Add your API keys in Settings to get started.".into();
            s.overlay = OverlayState { status: Status::Error, text: "Add your AI provider key in Settings.".into(), label: None };
            ShotWindow::Workspace
        }
        "S12" => {
            s.listening = true;
            s.session_started_at = Some(Instant::now() - Duration::from_secs(94));
            s.clock_override = Some("01:37".into());
            s.busy = false;
            s.overlay = OverlayState { status: Status::Thinking, text: "Thinking…".into(), label: Some("Ask AI".into()) };
            ShotWindow::Overlay { transcript_open: false }
        }
        "S13" => {
            s.overlay = OverlayState { status: Status::Error, text: "Add your API keys in Meeting Copilot → Settings to get started.".into(), label: None };
            ShotWindow::Overlay { transcript_open: false }
        }
        "S04" => {
            s.overlay = OverlayState { status: Status::Idle, text: String::new(), label: Some("Ready".into()) };
            ShotWindow::Overlay { transcript_open: false }
        }
        "S05" => {
            s.selected_mode = "coding-interview".into();
            s.overlay = OverlayState { status: Status::Answer, text: CODE.into(), label: Some("Ask AI".into()) };
            ShotWindow::Overlay { transcript_open: false }
        }
        "S06" => {
            s.listening = true;
            s.session_started_at = Some(Instant::now() - Duration::from_secs(94));
            s.clock_override = Some("01:37".into());
            s.transcript = SHORT_TRANSCRIPT.into();
            s.overlay = OverlayState { status: Status::Recording, text: "Listening… Press Ctrl+Shift+\\ to end the session.".into(), label: None };
            ShotWindow::Overlay { transcript_open: true }
        }
        _ => ShotWindow::Workspace,
    };
    (s, window)
}

/// The eleven built-in modes as the original lists them (titles, groups, icons).
pub fn full_modes() -> Vec<ModeInfo> {
    copilot_core::modes::MeetingModes::new(std::env::temp_dir().join("copilot-shot-modes-none.json"))
        .list()
        .modes
        .into_iter()
        .map(|m| ModeInfo {
            id: m.mode.id,
            title: m.mode.title,
            group: m.mode.group,
            description: m.mode.description,
            instructions: m.mode.instructions,
            icon: m.mode.icon,
            built_in: m.built_in,
            reference_ids: m.mode.reference_ids,
        })
        .collect()
}

/// Saves RGBA pixels as PNG.
pub fn save_png(path: &str, width: u32, height: u32, rgba: Vec<u8>) -> Result<(), String> {
    let image = image::RgbaImage::from_raw(width, height, rgba).ok_or("bad capture buffer")?;
    image.save(path).map_err(|e| e.to_string())
}
