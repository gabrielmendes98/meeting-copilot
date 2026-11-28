//! `POST /v1/audio/transcriptions` (OpenAI) and `POST /openai/v1/audio/transcriptions` (Groq).
//!
//! The app sends multipart fields `file` (audio/wav), `model`, `language`, `response_format=json`
//! and an optional `prompt` (`src/transcription/cloud.ts`). The mock ignores what was said and
//! returns the next sentence of [`MEETING_SCRIPT`], cycling, except that silent audio (peak below
//! 120) gives `{"text": ""}` and does not advance the script.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::extract::{FromRequest, Multipart, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Map, Value, json};

use crate::AppState;
use crate::error::{ApiError, auth_state, check_auth, delay_override, forced_status};
use crate::log::{RecordedRequest, excerpt};
use crate::script::MEETING_SCRIPT;
use crate::wav;

struct UploadedFile {
    name: Option<String>,
    content_type: Option<String>,
    bytes: Vec<u8>,
}

#[derive(Default)]
struct Form {
    fields: Map<String, Value>,
    file: Option<UploadedFile>,
}

impl Form {
    fn field(&self, name: &str) -> Option<&str> {
        self.fields.get(name).and_then(Value::as_str)
    }
}

async fn read_form(request: Request) -> Result<Form, ApiError> {
    let mut multipart = Multipart::from_request(request, &())
        .await
        .map_err(|e| ApiError::invalid(format!("Expected a multipart/form-data body: {e}")))?;
    let mut form = Form::default();
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| ApiError::invalid(format!("Could not read the multipart body: {e}")))?
    {
        let Some(name) = field.name().map(str::to_string) else {
            continue;
        };
        if name == "file" {
            let file_name = field.file_name().map(str::to_string);
            let content_type = field.content_type().map(str::to_string);
            let bytes = field
                .bytes()
                .await
                .map_err(|e| ApiError::invalid(format!("Could not read the uploaded file: {e}")))?;
            form.file = Some(UploadedFile {
                name: file_name,
                content_type,
                bytes: bytes.to_vec(),
            });
        } else {
            let text = field.text().await.map_err(|e| {
                ApiError::invalid(format!("Could not read the '{name}' field: {e}"))
            })?;
            form.fields.insert(name, Value::String(text));
        }
    }
    Ok(form)
}

pub async fn transcriptions(State(state): State<Arc<AppState>>, request: Request) -> Response {
    let path = request.uri().path().to_string();
    let headers = request.headers().clone();
    let mut record = RecordedRequest::new("POST", &path);
    record.auth = auth_state(&headers);
    let form = read_form(request).await;
    if let Ok(form) = &form {
        record.model = form.field("model").map(str::to_string);
        let fields: Map<String, Value> = form
            .fields
            .iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    Value::String(excerpt(v.as_str().unwrap_or_default())),
                )
            })
            .collect();
        record.note("fields", Value::Object(fields));
        if let Some(file) = &form.file {
            let mut summary = json!({
                "name": file.name,
                "content_type": file.content_type,
                "bytes": file.bytes.len(),
            });
            if let Some(info) = wav::analyze(&file.bytes) {
                summary["sample_rate"] = json!(info.sample_rate);
                summary["channels"] = json!(info.channels);
                summary["bits_per_sample"] = json!(info.bits_per_sample);
                summary["duration_ms"] = json!(info.duration_ms());
                summary["peak"] = json!(info.peak);
                summary["silent"] = json!(info.is_silent());
            }
            record.note("file", summary);
        }
    }
    let groq = path.starts_with("/openai/");
    let response = match respond(&state, &headers, form, groq, &mut record).await {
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

async fn respond(
    state: &AppState,
    headers: &HeaderMap,
    form: Result<Form, ApiError>,
    groq: bool,
    record: &mut RecordedRequest,
) -> Result<Response, ApiError> {
    check_auth(headers)?;
    if let Some(forced) = forced_status(headers)? {
        return Err(forced);
    }
    let delay = delay_override(headers)?;
    let form = form?;
    let file = form
        .file
        .as_ref()
        .ok_or_else(|| ApiError::missing("file"))?;
    if form.field("model").is_none_or(|m| m.trim().is_empty()) {
        return Err(ApiError::missing("model"));
    }
    let format = form
        .field("response_format")
        .map(str::trim)
        .unwrap_or("json")
        .to_string();
    if !matches!(format.as_str(), "json" | "text" | "verbose_json") {
        return Err(ApiError::invalid(format!(
            "Invalid response_format '{format}'. The mock supports json, text and verbose_json."
        ))
        .with_param("response_format"));
    }
    let info = wav::analyze(&file.bytes).ok_or_else(|| {
        ApiError::invalid("Invalid file format. Supported formats: ['wav']")
            .with_param("file")
            .with_code("invalid_file_format")
    })?;

    let text = if info.is_silent() {
        String::new()
    } else {
        let index = state.script_cursor.fetch_add(1, Ordering::Relaxed) % MEETING_SCRIPT.len();
        record.note("script_index", index);
        MEETING_SCRIPT[index].to_string()
    };
    record.note("text", text.clone());
    if let Some(ms) = delay.filter(|ms| *ms > 0) {
        tokio::time::sleep(Duration::from_millis(ms)).await;
    }

    Ok(match format.as_str() {
        "text" => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
            format!("{text}\n"),
        )
            .into_response(),
        _ => {
            let mut body = if format == "verbose_json" {
                let seconds = info.duration_ms() as f64 / 1000.0;
                json!({
                    "task": "transcribe",
                    "language": form.field("language").unwrap_or("en"),
                    "duration": seconds,
                    "text": text,
                    "segments": if text.is_empty() { json!([]) } else {
                        json!([{ "id": 0, "seek": 0, "start": 0.0, "end": seconds, "text": format!(" {text}") }])
                    },
                })
            } else {
                json!({ "text": text })
            };
            if groq {
                body["x_groq"] = json!({ "id": format!("req_mock{:06}", state.completion_ids.fetch_add(1, Ordering::Relaxed) + 1) });
            }
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "application/json")],
                body.to_string(),
            )
                .into_response()
        }
    })
}
