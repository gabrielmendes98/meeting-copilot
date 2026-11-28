//! Cloud transcription, from the cloud parts of `tests/transcription.test.cjs`.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::extract::Multipart;
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use super::serve;
use crate::stt::*;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Field {
    file_name: Option<String>,
    content_type: Option<String>,
    bytes: Vec<u8>,
}

#[derive(Clone, Default)]
struct Upload {
    hits: Arc<AtomicUsize>,
    auth: Arc<Mutex<Vec<String>>>,
    fields: Arc<Mutex<Vec<BTreeMap<String, Field>>>>,
}

impl Upload {
    fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
    fn field(&self, request: usize, name: &str) -> Option<Field> {
        self.fields.lock().unwrap()[request].get(name).cloned()
    }
    fn text(&self, request: usize, name: &str) -> Option<String> {
        self.field(request, name).map(|field| String::from_utf8(field.bytes).unwrap())
    }
}

/// A transcription endpoint answering every upload with `respond()`.
async fn endpoint<F>(respond: F) -> (String, Upload)
where
    F: Fn() -> Response + Clone + Send + Sync + 'static,
{
    let upload = Upload::default();
    let seen = upload.clone();
    let router = Router::new().route(
        "/v1/audio/transcriptions",
        post(move |headers: HeaderMap, mut multipart: Multipart| {
            let respond = respond.clone();
            let seen = seen.clone();
            async move {
                seen.hits.fetch_add(1, Ordering::SeqCst);
                let auth = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).unwrap_or("");
                seen.auth.lock().unwrap().push(auth.to_string());
                let mut fields = BTreeMap::new();
                while let Some(field) = multipart.next_field().await.unwrap() {
                    let name = field.name().unwrap_or_default().to_string();
                    let file_name = field.file_name().map(str::to_string);
                    let content_type = field.content_type().map(str::to_string);
                    let bytes = field.bytes().await.unwrap().to_vec();
                    fields.insert(name, Field { file_name, content_type, bytes });
                }
                seen.fields.lock().unwrap().push(fields);
                respond()
            }
        }),
    );
    (format!("{}/v1/audio/transcriptions", serve(router).await), upload)
}

fn json(body: &'static str) -> Response {
    ([(header::CONTENT_TYPE, "application/json")], body).into_response()
}

fn at(url: &str, target: SttTarget) -> SttTarget {
    SttTarget { url: url.to_string(), ..target }
}

async fn run(transcriber: &CloudTranscriber, wav: Vec<u8>) -> Result<String, String> {
    transcriber.transcribe(wav, "clip.wav", None, false, CancellationToken::new()).await
}

#[test]
fn provider_defaults_match_the_original_configuration() {
    let openai = SttTarget::openai("openai-key");
    assert_eq!(openai.url, "https://api.openai.com/v1/audio/transcriptions");
    assert_eq!(openai.model, "gpt-4o-mini-transcribe");
    let groq = SttTarget::groq("groq-key");
    assert_eq!(groq.url, "https://api.groq.com/openai/v1/audio/transcriptions");
    assert_eq!(groq.model, "whisper-large-v3-turbo");
}

// 'cloud adapter maps both providers to multipart English requests'
#[tokio::test]
async fn maps_both_providers_to_multipart_english_requests() {
    for target in [SttTarget::openai("openai-key"), SttTarget::groq("groq-key")] {
        let (url, upload) = endpoint(|| json("{\"text\":\" Hello meeting. \"}")).await;
        let provider = target.provider.clone();
        let model = target.model.clone();
        let transcriber = CloudTranscriber::new(at(&url, target), "en-US");
        assert_eq!(run(&transcriber, vec![0; 128]).await.unwrap(), "Hello meeting.");
        assert_eq!(upload.auth.lock().unwrap()[0], format!("Bearer {provider}-key"));
        assert_eq!(upload.text(0, "model").unwrap(), model);
        assert_eq!(upload.text(0, "language").unwrap(), "en");
        assert_eq!(upload.text(0, "response_format").unwrap(), "json");
        let file = upload.field(0, "file").unwrap();
        assert_eq!(file.file_name.as_deref(), Some("clip.wav"));
        assert_eq!(file.content_type.as_deref(), Some("audio/wav"));
        assert_eq!(file.bytes.len(), 128);
        assert_eq!(upload.field(0, "prompt"), None);
        transcriber.dispose();
    }
}

#[tokio::test]
async fn sends_the_previous_transcript_as_prompt_and_the_audio_language() {
    let (url, upload) = endpoint(|| json("{\"text\":\"Olá\"}")).await;
    let transcriber = CloudTranscriber::new(at(&url, SttTarget::openai("key")), "pt-BR");
    assert_eq!(transcriber.language(), "pt");
    let text = transcriber
        .transcribe(vec![0; 128], "0001.wav", Some("the end of what was said"), false, CancellationToken::new())
        .await;
    assert_eq!(text.unwrap(), "Olá");
    assert_eq!(upload.text(0, "language").unwrap(), "pt");
    assert_eq!(upload.text(0, "prompt").unwrap(), "the end of what was said");
    transcriber.transcribe(vec![0; 128], "0002.wav", Some(""), false, CancellationToken::new()).await.unwrap();
    assert_eq!(upload.field(1, "prompt"), None, "an empty prompt is not sent");
    assert_eq!(CloudTranscriber::new(SttTarget::openai("key"), "").language(), "en");
}

// 'cloud adapter rejects empty audio, malformed output, and HTTP failures'
#[tokio::test]
async fn rejects_empty_audio_malformed_output_and_http_failures() {
    let (url, upload) = endpoint(|| json("{\"text\":\"unused\"}")).await;
    let transcriber = CloudTranscriber::new(at(&url, SttTarget::openai("key")), "en-US");
    let error = run(&transcriber, vec![0; 44]).await.unwrap_err();
    assert!(error.contains("audio is empty"));
    assert_eq!(upload.hits(), 0, "must not upload empty audio");

    type Case = (fn() -> Response, &'static str);
    let cases: [Case; 6] = [
        (|| json("{\"text\":\" \"}"), "Transcription came back empty."),
        (|| json("{\"text\":123}"), "Transcription came back empty."),
        (|| json("null"), "Transcription came back empty."),
        (|| "bad json".into_response(), "Transcription failed: "),
        (|| (StatusCode::UNAUTHORIZED, "invalid key").into_response(), "STT failed (401): invalid key"),
        (|| (StatusCode::INTERNAL_SERVER_ERROR, "x".repeat(500)).into_response(), "STT failed (500): "),
    ];
    for (respond, expected) in cases {
        let (url, _) = endpoint(respond).await;
        let transcriber = CloudTranscriber::new(at(&url, SttTarget::openai("key")), "en-US");
        let error = run(&transcriber, vec![0; 128]).await.unwrap_err();
        assert!(error.starts_with(expected), "{error}");
        if expected == "STT failed (500): " {
            assert_eq!(error, format!("STT failed (500): {}", "x".repeat(400)), "the body is cut to 400 characters");
        }
    }
}

#[tokio::test]
async fn live_requests_allow_empty_text() {
    let (url, _) = endpoint(|| json("{\"text\":\" \"}")).await;
    let transcriber = CloudTranscriber::new(at(&url, SttTarget::groq("key")), "en-US");
    let text = transcriber.transcribe(vec![0; 128], "0001.wav", None, true, CancellationToken::new()).await;
    assert_eq!(text.unwrap(), "");
}

/// An endpoint that announces each upload and never answers.
async fn hanging() -> (String, Arc<Notify>) {
    let started = Arc::new(Notify::new());
    let notify = started.clone();
    let router = Router::new().route(
        "/v1/audio/transcriptions",
        post(move || {
            let notify = notify.clone();
            async move {
                notify.notify_one();
                std::future::pending::<StatusCode>().await
            }
        }),
    );
    (format!("{}/v1/audio/transcriptions", serve(router).await), started)
}

// 'cloud shutdown cancels an in-flight upload'
#[tokio::test]
async fn shutdown_cancels_an_in_flight_upload() {
    let (url, started) = hanging().await;
    let transcriber = Arc::new(CloudTranscriber::new(at(&url, SttTarget::openai("key")), "en-US"));
    let job = {
        let transcriber = transcriber.clone();
        tokio::spawn(async move { run(&transcriber, vec![0; 128]).await })
    };
    started.notified().await;
    transcriber.dispose();
    let error = job.await.unwrap().unwrap_err();
    assert!(error.contains("cancelled or timed out"));
    assert_eq!(error, ABORTED_MESSAGE);
}

#[tokio::test]
async fn cancellation_and_timeout_abort_the_upload() {
    let (url, started) = hanging().await;
    let transcriber = CloudTranscriber::new(at(&url, SttTarget::openai("key")), "en-US");
    let cancel = CancellationToken::new();
    let trigger = cancel.clone();
    tokio::spawn(async move {
        started.notified().await;
        trigger.cancel();
    });
    let error = transcriber.transcribe(vec![0; 128], "clip.wav", None, false, cancel).await.unwrap_err();
    assert_eq!(error, ABORTED_MESSAGE);

    let (url, _) = hanging().await;
    let transcriber =
        CloudTranscriber::new(at(&url, SttTarget::openai("key")), "en-US").with_timeout(Duration::from_millis(100));
    assert_eq!(run(&transcriber, vec![0; 128]).await.unwrap_err(), ABORTED_MESSAGE);
}

// 'disposing during file preparation prevents a later upload'
#[tokio::test]
async fn disposing_prevents_a_later_upload() {
    let (url, upload) = endpoint(|| json("{\"text\":\"unused\"}")).await;
    let transcriber = CloudTranscriber::new(at(&url, SttTarget::openai("key")), "en-US");
    transcriber.dispose();
    let error = run(&transcriber, vec![0; 128]).await.unwrap_err();
    assert!(error.contains("cancelled"));
    assert_eq!(error, CANCELLED_MESSAGE);
    assert_eq!(upload.hits(), 0, "a disposed adapter must not begin an upload");
}

// 'factory creates the selected adapter and rejects missing cloud keys'
#[test]
fn factory_rejects_missing_cloud_keys() {
    for target in [SttTarget::openai(""), SttTarget::groq("")] {
        let error = CloudTranscriber::create(target, "en-US").err().unwrap();
        assert!(error.contains("STT_PROVIDER_API_KEY is not set"));
    }
    assert!(CloudTranscriber::create(SttTarget::groq("key"), "en-US").is_ok());
}
