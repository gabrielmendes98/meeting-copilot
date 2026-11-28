//! Test automation (only when `COPILOT_AUTOMATION=<dir>` is set): reads commands from
//! `<dir>/commands.txt` and writes the app state to `<dir>/state.json` after each one,
//! so end-to-end checks can drive every flow against the mock server.
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::*;

use crate::controller::{Action, AskTarget, Store, StoreEvent};
use crate::model::Page;
use crate::windows::AppWindows;

pub fn start(store: Entity<Store>, cx: &mut App) {
    let Some(dir) = std::env::var_os("COPILOT_AUTOMATION").map(PathBuf::from) else { return };
    let _ = std::fs::create_dir_all(&dir);
    let commands = dir.join("commands.txt");
    let _ = std::fs::write(&commands, "");
    cx.spawn(async move |cx| {
        let mut done = 0usize;
        loop {
            cx.background_executor().timer(Duration::from_millis(100)).await;
            let text = std::fs::read_to_string(&commands).unwrap_or_default();
            let lines: Vec<String> = text.lines().map(str::to_string).collect();
            for line in lines.iter().skip(done) {
                cx.update(|cx| run(line, &store, cx));
            }
            done = lines.len();
            cx.update(|cx| write_state(&dir, &store, cx));
        }
    })
    .detach();
}

fn run(line: &str, store: &Entity<Store>, cx: &mut App) {
    let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
    let arg = arg.to_string();
    let action = match cmd {
        "capture" => Action::Capture,
        "pause" => Action::Pause,
        "end" => Action::EndSession,
        "chat" => Action::Chat { question: arg, screen: false, smart: false },
        "chat-screen" => Action::Chat { question: arg, screen: true, smart: false },
        "cancel" => Action::CancelChat,
        "newchat" => Action::NewChat,
        "improve" => Action::ImproveSolution,
        "improve-shortcut" => Action::ImproveSolutionShortcut,
        "screen" => Action::SetScreenContext(arg == "on"),
        "screenshot" => Action::Screenshot,
        "full-screenshot" => Action::FullScreenshot,
        "stealth" => Action::ToggleStealth,
        "protect" => Action::ToggleScreenShareProtection,
        "toggle-overlay" => Action::ToggleOverlay,
        "ask-shortcut" => Action::AskShortcut,
        "screenshot-file" => {
            if let Ok(png) = std::fs::read(&arg) {
                store.update(cx, |s, cx| s.ask_about_png(png, cx));
            }
            return;
        }
        "ask-in" => {
            let target = if arg == "overlay" { AskTarget::Overlay } else { AskTarget::Workspace };
            store.update(cx, |_, cx| cx.emit(StoreEvent::AskShortcut(target)));
            return;
        }
        "type-workspace" => {
            if let Some((handle, view, _)) = cx.global::<AppWindows>().workspace.clone() {
                let _ = handle.update(cx, |_, window, cx| view.update(cx, |v, cx| v.set_question(arg, window, cx)));
            }
            return;
        }
        "move" => {
            let (x, y) = arg.split_once(',').unwrap_or(("0", "0"));
            Action::MoveOverlay(x.parse().unwrap_or(0), y.parse().unwrap_or(0))
        }
        "opacity" => Action::OverlayOpacity(arg.parse().unwrap_or(0.)),
        "reset-overlay" => Action::ResetOverlay,
        "page" => Action::OpenPage(match arg.as_str() {
            "transcript" => Page::Transcript,
            "history" => Page::History,
            "context" => Page::Context,
            "modes" => Page::Modes,
            "settings" => Page::Settings,
            _ => Page::Meeting,
        }),
        "mode" => Action::ChooseMode(arg),
        "save-mode" => {
            let (title, instructions) = arg.split_once('|').unwrap_or((&arg, ""));
            Action::SaveMode { id: None, title: title.into(), instructions: instructions.into(), references: None }
        }
        "search" => Action::SearchMeetings(arg),
        "open-first-meeting" => match store.read(cx).state.meetings.first() {
            Some(m) => Action::OpenMeeting(m.id.clone()),
            None => return,
        },
        "notes-first-meeting" => match store.read(cx).state.meetings.first() {
            Some(m) => Action::GenerateNotes(m.id.clone()),
            None => return,
        },
        "copy-first-meeting" => match store.read(cx).state.meetings.first() {
            Some(m) => Action::ExportMeeting { id: m.id.clone(), copy: true },
            None => return,
        },
        "ask-history" => Action::AskHistory { id: None, question: arg.clone(), query: String::new() },
        "add-context" => {
            Store::dispatch_paths(store, vec![PathBuf::from(arg)], cx);
            return;
        }
        "remove-first-context" => match store.read(cx).state.context_files.first() {
            Some(f) => Action::RemoveContext(f.id.clone()),
            None => return,
        },
        "save-context" => Action::SaveContextText(arg),
        "save-settings" => Action::SaveSettings(
            arg.split(';').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.to_string(), v.to_string())).collect(),
        ),
        "check-permissions" => Action::CheckPermissions,
        "quit" => Action::Quit,
        _ => return,
    };
    Store::dispatch(store, action, cx);
}

fn write_state(dir: &std::path::Path, store: &Entity<Store>, cx: &App) {
    let s = &store.read(cx).state;
    let windows = cx.global::<AppWindows>();
    let overlay_rect = windows.overlay.as_ref().map(|o| crate::win::client_rect(o.2));
    let overlay_shown = windows.overlay.as_ref().map(|o| crate::win::visible(o.2));
    let json = serde_json::json!({
        "page": format!("{:?}", s.page),
        "status": format!("{:?}", s.overlay.status),
        "overlayText": s.overlay.text,
        "overlayVisible": s.overlay_visible,
        "overlayShown": overlay_shown,
        "overlayRect": overlay_rect,
        "opacity": s.overlay_opacity,
        "latestReply": s.latest_reply,
        "transcript": s.transcript,
        "busy": s.busy,
        "listening": s.listening,
        "session": s.session_started_at.is_some(),
        "conversation": s.conversation.iter().map(|t| serde_json::json!({"q": t.question, "a": t.answer.chars().take(80).collect::<String>()})).collect::<Vec<_>>(),
        "chatActive": s.chat_active,
        "useScreen": s.use_screen_context,
        "stealth": s.stealth,
        "protection": s.screen_share_protection,
        "configurationError": s.configuration_error,
        "selectedMode": s.selected_mode,
        "modes": s.modes.iter().map(|m| m.id.clone()).collect::<Vec<_>>(),
        "contextFiles": s.context_files.iter().map(|f| serde_json::json!({"name": f.name, "available": f.available, "error": f.error})).collect::<Vec<_>>(),
        "contextText": s.context_text,
        "meetings": s.meetings.iter().map(|m| serde_json::json!({"title": m.title, "hasNotes": m.has_notes})).collect::<Vec<_>>(),
        "notice": s.notice.as_ref().map(|n| serde_json::json!({"text": n.text, "error": n.error})),
        "settings": s.settings,
        "hasAgentKey": s.has_agent_key,
        "hasSttKey": s.has_stt_key,
        "stealthAvailable": s.stealth_available,
        "permissionStatus": s.permission_status,
    });
    let _ = std::fs::write(dir.join("state.json"), serde_json::to_string_pretty(&json).unwrap_or_default());
}
