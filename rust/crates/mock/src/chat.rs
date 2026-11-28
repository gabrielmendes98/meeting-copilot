//! `POST /v1/chat/completions`: streamed (SSE) and non-streamed Chat Completions, and
//! `POST /v1/responses`: streamed Responses.

use std::convert::Infallible;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axum::body::{Body, Bytes};
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use serde_json::{Value, json};

use crate::AppState;
use crate::error::{ApiError, check_auth, delay_override, forced_status};
use crate::log::{RecordedRequest, excerpt};
use crate::replies::{self, Prompt, REFUSAL};

/// What the mock reads from a Chat Completions body.
#[derive(Debug, Clone)]
pub struct ChatRequest {
    pub model: String,
    pub stream: bool,
    pub include_usage: bool,
    pub reasoning_effort: Option<String>,
    pub prompt: Prompt,
    /// Per message: `{role, text, chars, images}` with text cut to an excerpt.
    pub messages: Vec<Value>,
}

/// Parses a request body tolerantly: `content` may be a string, an array of parts, or null.
pub fn parse_chat(body: &[u8]) -> Result<ChatRequest, ApiError> {
    let Ok(Value::Object(root)) = serde_json::from_slice::<Value>(body) else {
        return Err(ApiError::invalid(
            "We could not parse the JSON body of your request. The body must be a JSON object.",
        ));
    };
    let model = root
        .get("model")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or_default();
    if model.is_empty() {
        return Err(ApiError::invalid("you must provide a model parameter").with_param("model"));
    }
    let Some(messages) = root.get("messages").and_then(Value::as_array) else {
        return Err(ApiError::missing("messages"));
    };
    if messages.is_empty() {
        return Err(ApiError::invalid(
            "Invalid 'messages': empty array. Expected an array with minimum length 1, but got an empty array instead.",
        )
        .with_param("messages")
        .with_code("empty_array"));
    }

    let mut prompt = Prompt::default();
    let mut instructions = Vec::new();
    let mut summaries = Vec::new();
    for message in messages {
        let role = message
            .get("role")
            .and_then(Value::as_str)
            .unwrap_or("user");
        let (text, images) = content_text(message.get("content"));
        prompt.images += images;
        summaries.push(json!({
            "role": role,
            "text": excerpt(&text),
            "chars": text.chars().count(),
            "images": images,
        }));
        match role {
            "system" | "developer" => instructions.push(text),
            "user" => prompt.user_text = text,
            _ => {}
        }
    }
    prompt.instructions = instructions.join("\n");

    Ok(ChatRequest {
        model: model.to_string(),
        stream: root.get("stream").and_then(Value::as_bool).unwrap_or(false),
        include_usage: root
            .get("stream_options")
            .and_then(|o| o.get("include_usage"))
            .and_then(Value::as_bool)
            .unwrap_or(false),
        reasoning_effort: root
            .get("reasoning_effort")
            .and_then(Value::as_str)
            .map(str::to_string),
        prompt,
        messages: summaries,
    })
}

/// Text parts joined with newlines, and the number of image parts.
fn content_text(content: Option<&Value>) -> (String, usize) {
    match content {
        Some(Value::String(text)) => (text.clone(), 0),
        Some(Value::Array(parts)) => {
            let mut texts = Vec::new();
            let mut images = 0;
            for part in parts {
                match part.get("type").and_then(Value::as_str) {
                    Some("text" | "input_text") => {
                        if let Some(text) = part.get("text").and_then(Value::as_str) {
                            texts.push(text);
                        }
                    }
                    Some("image_url" | "input_image") => images += 1,
                    _ => {}
                }
            }
            (texts.join("\n"), images)
        }
        _ => (String::new(), 0),
    }
}

/// `x-mock-finish: length|content_filter`; `stop` is accepted as the normal ending.
fn finish_override(headers: &HeaderMap) -> Result<&'static str, ApiError> {
    let Some(value) = headers.get("x-mock-finish") else {
        return Ok("stop");
    };
    match value
        .to_str()
        .map(|v| v.trim().to_ascii_lowercase())
        .as_deref()
    {
        Ok("stop") => Ok("stop"),
        Ok("length") => Ok("length"),
        Ok("content_filter") => Ok("content_filter"),
        _ => Err(
            ApiError::invalid("x-mock-finish must be length or content_filter.")
                .with_param("x-mock-finish"),
        ),
    }
}

fn wants_refusal(headers: &HeaderMap) -> bool {
    headers
        .get("x-mock-refusal")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes"))
}

pub async fn chat_completions(
    State(state): State<Arc<AppState>>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut record = RecordedRequest::new("POST", uri.path());
    let parsed = parse_chat(&body);
    if let Ok(request) = &parsed {
        record.model = Some(request.model.clone());
        record.image_count = request.prompt.images;
        record.note("stream", request.stream);
        record.note("reasoning_effort", request.reasoning_effort.clone());
        record.note("messages", request.messages.clone());
        if let Some(question) = question_of(&request.prompt.user_text) {
            record.note("question", excerpt(&question));
        }
    }
    let response = match respond(&state, &headers, parsed, &mut record) {
        Ok(response) => response,
        Err(error) => {
            record.error = Some(error.message.clone());
            error.into_response()
        }
    };
    record.status = response.status().as_u16();
    state.record(record);
    response
}

/// A Responses body as the equivalent Chat Completions body.
fn responses_as_chat(body: &[u8]) -> Result<Vec<u8>, ApiError> {
    let Ok(root) = serde_json::from_slice::<Value>(body) else {
        return Err(ApiError::invalid(
            "We could not parse the JSON body of your request. The body must be a JSON object.",
        ));
    };
    let Some(input) = root.get("input").and_then(Value::as_array) else {
        return Err(ApiError::missing("input"));
    };
    let mut messages = vec![json!({ "role": "system", "content": root.get("instructions") })];
    messages.extend(input.iter().cloned());
    Ok(json!({
        "model": root.get("model"),
        "stream": root.get("stream"),
        "reasoning_effort": root.get("reasoning").and_then(|r| r.get("effort")),
        "messages": messages,
    })
    .to_string()
    .into_bytes())
}

/// Responses, always streamed.
pub async fn responses(
    State(state): State<Arc<AppState>>,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let mut record = RecordedRequest::new("POST", uri.path());
    let parsed = responses_as_chat(&body).and_then(|chat| parse_chat(&chat));
    if let Ok(request) = &parsed {
        record.model = Some(request.model.clone());
        record.image_count = request.prompt.images;
        record.note("stream", request.stream);
        record.note("reasoning_effort", request.reasoning_effort.clone());
        record.note("messages", request.messages.clone());
        if let Some(question) = question_of(&request.prompt.user_text) {
            record.note("question", excerpt(&question));
        }
    }
    let response = match respond_with_events(&state, &headers, parsed, &mut record) {
        Ok(response) => response,
        Err(error) => {
            record.error = Some(error.message.clone());
            error.into_response()
        }
    };
    record.status = response.status().as_u16();
    state.record(record);
    response
}

fn respond_with_events(
    state: &AppState,
    headers: &HeaderMap,
    parsed: Result<ChatRequest, ApiError>,
    record: &mut RecordedRequest,
) -> Result<Response, ApiError> {
    record.auth = crate::error::auth_state(headers);
    check_auth(headers)?;
    if let Some(forced) = forced_status(headers)? {
        return Err(forced);
    }
    let request = parsed?;
    let finish = finish_override(headers)?;
    let refusal = wants_refusal(headers);
    let delay = delay_override(headers)?
        .map(Duration::from_millis)
        .unwrap_or(state.config.delay);
    let kind = replies::classify(&request.prompt);
    let full = replies::reply(kind, &request.prompt);
    record.note(
        "reply_kind",
        if refusal { "refusal" } else { kind.as_str() },
    );
    record.note("finish_reason", finish);
    let reply = Reply::new(&full, finish, refusal);
    Ok(sse(response_events(&reply), delay))
}

/// The Responses events of a reply: one text delta per word, then how it ended.
fn response_events(reply: &Reply) -> Vec<String> {
    let event = |value: Value| {
        format!(
            "event: {}\ndata: {value}\n\n",
            value["type"].as_str().unwrap_or_default()
        )
    };
    let kind = if reply.refusal {
        "response.refusal.delta"
    } else {
        "response.output_text.delta"
    };
    let mut events = vec![event(json!({ "type": "response.created", "response": {} }))];
    events.extend(
        reply
            .chunks
            .iter()
            .map(|chunk| event(json!({ "type": kind, "delta": chunk }))),
    );
    events.push(event(match reply.finish {
        "stop" => json!({ "type": "response.completed", "response": { "service_tier": "ultrafast" } }),
        "length" => {
            json!({ "type": "response.incomplete", "response": { "incomplete_details": { "reason": "max_output_tokens" } } })
        }
        other => {
            json!({ "type": "response.incomplete", "response": { "incomplete_details": { "reason": other } } })
        }
    }));
    events
}

fn question_of(user_text: &str) -> Option<String> {
    let value: Value = serde_json::from_str(user_text).ok()?;
    value.get("question")?.as_str().map(str::to_string)
}

fn respond(
    state: &AppState,
    headers: &HeaderMap,
    parsed: Result<ChatRequest, ApiError>,
    record: &mut RecordedRequest,
) -> Result<Response, ApiError> {
    record.auth = crate::error::auth_state(headers);
    check_auth(headers)?;
    if let Some(forced) = forced_status(headers)? {
        return Err(forced);
    }
    let request = parsed?;
    let finish = finish_override(headers)?;
    let refusal = wants_refusal(headers);
    let delay = delay_override(headers)?
        .map(Duration::from_millis)
        .unwrap_or(state.config.delay);

    let kind = replies::classify(&request.prompt);
    let full = replies::reply(kind, &request.prompt);
    record.note(
        "reply_kind",
        if refusal { "refusal" } else { kind.as_str() },
    );
    record.note("finish_reason", finish);

    let meta = Meta {
        id: format!(
            "chatcmpl-mock{:06}",
            state.completion_ids.fetch_add(1, Ordering::Relaxed) + 1
        ),
        created: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        model: request.model.clone(),
    };
    let reply = Reply::new(&full, finish, refusal);
    let usage = usage(&request.prompt, reply.text());
    if request.stream {
        Ok(stream_response(
            &meta,
            &reply,
            request.include_usage.then_some(usage),
            delay,
        ))
    } else {
        Ok(completion_response(&meta, &reply, usage))
    }
}

struct Meta {
    id: String,
    created: u64,
    model: String,
}

/// The reply after applying `x-mock-finish` and `x-mock-refusal`.
struct Reply<'a> {
    chunks: Vec<&'a str>,
    refusal: bool,
    finish: &'static str,
}

impl<'a> Reply<'a> {
    fn new(full: &'a str, finish: &'static str, refusal: bool) -> Self {
        let mut chunks = replies::word_chunks(if refusal { REFUSAL } else { full });
        if finish != "stop" && !refusal {
            // Cut the answer short, like a provider that stops mid-answer.
            chunks.truncate((chunks.len() / 2).max(1));
        }
        Self {
            chunks,
            refusal,
            finish: if refusal { "stop" } else { finish },
        }
    }

    fn text(&self) -> String {
        self.chunks.concat()
    }
}

fn usage(prompt: &Prompt, completion: String) -> Value {
    let prompt_tokens = (prompt.instructions.chars().count() + prompt.user_text.chars().count())
        .div_ceil(4)
        + prompt.images * 85;
    let completion_tokens = completion.chars().count().div_ceil(4).max(1);
    json!({
        "prompt_tokens": prompt_tokens,
        "completion_tokens": completion_tokens,
        "total_tokens": prompt_tokens + completion_tokens,
    })
}

fn completion_response(meta: &Meta, reply: &Reply, usage: Value) -> Response {
    let text = reply.text();
    let message = if reply.refusal {
        json!({ "role": "assistant", "content": null, "refusal": text })
    } else {
        json!({ "role": "assistant", "content": text, "refusal": null })
    };
    let body = json!({
        "id": meta.id,
        "object": "chat.completion",
        "created": meta.created,
        "model": meta.model,
        "system_fingerprint": "fp_mock",
        "choices": [{ "index": 0, "message": message, "logprobs": null, "finish_reason": reply.finish }],
        "usage": usage,
    });
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json")],
        body.to_string(),
    )
        .into_response()
}

fn chunk_event(meta: &Meta, delta: Value, finish: Option<&str>) -> String {
    let chunk = json!({
        "id": meta.id,
        "object": "chat.completion.chunk",
        "created": meta.created,
        "model": meta.model,
        "system_fingerprint": "fp_mock",
        "choices": [{ "index": 0, "delta": delta, "logprobs": null, "finish_reason": finish }],
    });
    format!("data: {chunk}\n\n")
}

/// The SSE events for a streamed reply: a role chunk, one chunk per word, a finish chunk,
/// an optional usage chunk, then `data: [DONE]`.
fn stream_events(meta: &Meta, reply: &Reply, usage: Option<Value>) -> Vec<String> {
    let field = if reply.refusal { "refusal" } else { "content" };
    let mut events = Vec::with_capacity(reply.chunks.len() + 4);
    events.push(chunk_event(
        meta,
        if reply.refusal {
            json!({ "role": "assistant", "content": null, "refusal": "" })
        } else {
            json!({ "role": "assistant", "content": "", "refusal": null })
        },
        None,
    ));
    for chunk in &reply.chunks {
        events.push(chunk_event(meta, json!({ field: chunk }), None));
    }
    events.push(chunk_event(meta, json!({}), Some(reply.finish)));
    if let Some(usage) = usage {
        let chunk = json!({
            "id": meta.id,
            "object": "chat.completion.chunk",
            "created": meta.created,
            "model": meta.model,
            "system_fingerprint": "fp_mock",
            "choices": [],
            "usage": usage,
        });
        events.push(format!("data: {chunk}\n\n"));
    }
    events.push("data: [DONE]\n\n".to_string());
    events
}

fn stream_response(meta: &Meta, reply: &Reply, usage: Option<Value>, delay: Duration) -> Response {
    sse(stream_events(meta, reply, usage), delay)
}

fn sse(events: Vec<String>, delay: Duration) -> Response {
    let stream = futures_util::stream::iter(events.into_iter().enumerate()).then(
        move |(i, event)| async move {
            if i > 0 && !delay.is_zero() {
                tokio::time::sleep(delay).await;
            }
            Ok::<_, Infallible>(Bytes::from(event))
        },
    );
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/event-stream; charset=utf-8")
        .header(header::CACHE_CONTROL, "no-cache")
        .body(Body::from_stream(stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_app_request_shape() {
        let body = json!({
            "model": "gpt-4.1-mini",
            "reasoning_effort": "low",
            "messages": [
                { "role": "system", "content": "Screenshot only" },
                { "role": "user", "content": [
                    { "type": "text", "text": "Transcript" },
                    { "type": "image_url", "image_url": { "url": "data:image/png;base64,cG5n" } },
                ]},
            ],
            "stream": true,
        });
        let request = parse_chat(body.to_string().as_bytes()).unwrap();
        assert_eq!(request.model, "gpt-4.1-mini");
        assert!(request.stream);
        assert_eq!(request.reasoning_effort.as_deref(), Some("low"));
        assert_eq!(request.prompt.instructions, "Screenshot only");
        assert_eq!(request.prompt.user_text, "Transcript");
        assert_eq!(request.prompt.images, 1);
        assert_eq!(request.messages[1]["images"], 1);
        assert!(
            !request
                .messages
                .iter()
                .any(|m| m.to_string().contains("cG5n"))
        );
    }

    #[test]
    fn rejects_bad_bodies() {
        assert_eq!(
            parse_chat(b"not json").unwrap_err().status,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            parse_chat(b"[]").unwrap_err().status,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            parse_chat(br#"{"messages":[{"role":"user","content":"hi"}]}"#)
                .unwrap_err()
                .param,
            Some("model")
        );
        assert_eq!(
            parse_chat(br#"{"model":"m"}"#).unwrap_err().code,
            Some("missing_required_parameter")
        );
        assert_eq!(
            parse_chat(br#"{"model":"m","messages":[]}"#)
                .unwrap_err()
                .code,
            Some("empty_array")
        );
        // Image-only and null content are fine.
        let image_only = br#"{"model":"m","messages":[{"role":"user","content":[{"type":"image_url","image_url":{"url":"data:,"}}]},{"role":"assistant","content":null}]}"#;
        assert_eq!(parse_chat(image_only).unwrap().prompt.images, 1);
    }

    #[test]
    fn stream_events_match_the_openai_chunk_shape() {
        let meta = Meta {
            id: "chatcmpl-1".into(),
            created: 1,
            model: "m".into(),
        };
        let reply = Reply::new("Hello world", "stop", false);
        let events = stream_events(&meta, &reply, None);
        assert_eq!(events.len(), 5);
        let parse = |event: &str| -> Value {
            let data = event
                .strip_prefix("data: ")
                .and_then(|e| e.strip_suffix("\n\n"))
                .unwrap();
            serde_json::from_str(data).unwrap()
        };
        let first = parse(&events[0]);
        assert_eq!(first["object"], "chat.completion.chunk");
        assert_eq!(
            first["choices"][0]["delta"],
            json!({ "role": "assistant", "content": "", "refusal": null })
        );
        assert_eq!(
            parse(&events[2])["choices"][0]["delta"],
            json!({ "content": " world" })
        );
        assert_eq!(
            parse(&events[3])["choices"][0],
            json!({ "index": 0, "delta": {}, "logprobs": null, "finish_reason": "stop" })
        );
        assert_eq!(events[4], "data: [DONE]\n\n");

        let truncated = Reply::new("one two three four", "length", false);
        assert_eq!(truncated.text(), "one two");
        let refusal = Reply::new("ignored", "length", true);
        assert_eq!(refusal.finish, "stop");
        assert_eq!(
            parse(&stream_events(&meta, &refusal, None)[1])["choices"][0]["delta"],
            json!({ "refusal": "I'm" })
        );
    }
}
