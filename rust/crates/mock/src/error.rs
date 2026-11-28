//! OpenAI-style error bodies: `{"error": {"message", "type", "param", "code"}}`.

use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::json;

#[derive(Debug, Clone)]
pub struct ApiError {
    pub status: StatusCode,
    pub message: String,
    pub kind: &'static str,
    pub param: Option<&'static str>,
    pub code: Option<&'static str>,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>, kind: &'static str) -> Self {
        Self {
            status,
            message: message.into(),
            kind,
            param: None,
            code: None,
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(StatusCode::BAD_REQUEST, message, "invalid_request_error")
    }

    pub fn missing(param: &'static str) -> Self {
        Self {
            param: Some(param),
            code: Some("missing_required_parameter"),
            ..Self::invalid(format!("Missing required parameter: '{param}'."))
        }
    }

    pub fn with_code(mut self, code: &'static str) -> Self {
        self.code = Some(code);
        self
    }

    pub fn with_param(mut self, param: &'static str) -> Self {
        self.param = Some(param);
        self
    }

    /// The error body a real provider sends for `status`, used by `x-mock-status`.
    pub fn forced(status: StatusCode) -> Self {
        let (message, kind, code) = match status.as_u16() {
            400 => ("Invalid request.", "invalid_request_error", None),
            401 => (
                "Incorrect API key provided.",
                "invalid_request_error",
                Some("invalid_api_key"),
            ),
            403 => (
                "You are not allowed to access this resource.",
                "invalid_request_error",
                Some("permission_denied"),
            ),
            404 => (
                "The model does not exist or you do not have access to it.",
                "invalid_request_error",
                Some("model_not_found"),
            ),
            408 => ("Request timed out.", "timeout", None),
            413 => (
                "Request entity too large.",
                "invalid_request_error",
                Some("request_too_large"),
            ),
            429 => (
                "Rate limit reached for requests. Please try again later.",
                "requests",
                Some("rate_limit_exceeded"),
            ),
            500 => (
                "The server had an error while processing your request. Sorry about that!",
                "server_error",
                None,
            ),
            502 => ("Bad gateway.", "server_error", None),
            503 => (
                "The engine is currently overloaded, please try again later.",
                "server_error",
                Some("service_unavailable"),
            ),
            504 => ("Gateway timeout.", "server_error", None),
            code if code >= 500 => (
                "The server had an error while processing your request.",
                "server_error",
                None,
            ),
            _ => ("The request failed.", "invalid_request_error", None),
        };
        Self {
            status,
            message: message.to_string(),
            kind,
            param: None,
            code,
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = json!({
            "error": {
                "message": self.message,
                "type": self.kind,
                "param": self.param,
                "code": self.code,
            }
        });
        (
            self.status,
            [(header::CONTENT_TYPE, "application/json")],
            body.to_string(),
        )
            .into_response()
    }
}

/// How the request authenticated: `"bearer"`, `"missing"` or `"invalid"`.
pub fn auth_state(headers: &HeaderMap) -> &'static str {
    let Some(value) = headers.get(header::AUTHORIZATION) else {
        return "missing";
    };
    let Ok(value) = value.to_str() else {
        return "invalid";
    };
    match value.trim().split_once(' ') {
        Some((scheme, token))
            if scheme.eq_ignore_ascii_case("bearer") && !token.trim().is_empty() =>
        {
            "bearer"
        }
        _ if value.trim().is_empty() => "missing",
        _ => "invalid",
    }
}

/// Rejects requests without `Authorization: Bearer <key>`, like the real APIs do.
pub fn check_auth(headers: &HeaderMap) -> Result<(), ApiError> {
    match auth_state(headers) {
        "bearer" => Ok(()),
        "missing" => Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "You didn't provide an API key. You need to provide your API key in an Authorization header using Bearer auth (i.e. Authorization: Bearer YOUR_KEY).",
            "invalid_request_error",
        )),
        _ => Err(ApiError::new(
            StatusCode::UNAUTHORIZED,
            "Incorrect API key provided. Send it as an Authorization header of the form 'Bearer YOUR_KEY'.",
            "invalid_request_error",
        )
        .with_code("invalid_api_key")),
    }
}

/// `x-mock-status: <code>` forces an error response. `Ok(None)` when the header is absent.
pub fn forced_status(headers: &HeaderMap) -> Result<Option<ApiError>, ApiError> {
    let Some(value) = headers.get("x-mock-status") else {
        return Ok(None);
    };
    let code = value
        .to_str()
        .ok()
        .and_then(|v| v.trim().parse::<u16>().ok());
    match code.and_then(|c| StatusCode::from_u16(c).ok()) {
        Some(status) if (400..=599).contains(&status.as_u16()) => {
            Ok(Some(ApiError::forced(status)))
        }
        _ => Err(ApiError::invalid(format!(
            "x-mock-status must be an HTTP error status between 400 and 599, got {:?}.",
            String::from_utf8_lossy(value.as_bytes())
        ))
        .with_param("x-mock-status")),
    }
}

/// `x-mock-delay-ms: <n>` overrides the per-request delay. `Ok(None)` when absent.
pub fn delay_override(headers: &HeaderMap) -> Result<Option<u64>, ApiError> {
    let Some(value) = headers.get("x-mock-delay-ms") else {
        return Ok(None);
    };
    match value
        .to_str()
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
    {
        Some(ms) if ms <= 60_000 => Ok(Some(ms)),
        _ => Err(ApiError::invalid(
            "x-mock-delay-ms must be a whole number of milliseconds up to 60000.",
        )
        .with_param("x-mock-delay-ms")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut map = HeaderMap::new();
        for (name, value) in pairs {
            map.insert(*name, HeaderValue::from_static(value));
        }
        map
    }

    #[test]
    fn classifies_authorization() {
        assert_eq!(auth_state(&headers(&[])), "missing");
        assert_eq!(
            auth_state(&headers(&[("authorization", "Bearer sk-test")])),
            "bearer"
        );
        assert_eq!(
            auth_state(&headers(&[("authorization", "bearer gsk_test")])),
            "bearer"
        );
        assert_eq!(
            auth_state(&headers(&[("authorization", "Bearer ")])),
            "invalid"
        );
        assert_eq!(
            auth_state(&headers(&[("authorization", "Basic dXNlcjpwYXNz")])),
            "invalid"
        );
        assert_eq!(
            auth_state(&headers(&[("authorization", "sk-test")])),
            "invalid"
        );
    }

    #[test]
    fn parses_mock_status() {
        assert!(forced_status(&headers(&[])).unwrap().is_none());
        let forced = forced_status(&headers(&[("x-mock-status", "429")]))
            .unwrap()
            .unwrap();
        assert_eq!(forced.status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(forced.code, Some("rate_limit_exceeded"));
        for bad in ["200", "abc", "99", "600", ""] {
            let mut map = HeaderMap::new();
            map.insert("x-mock-status", HeaderValue::from_str(bad).unwrap());
            assert_eq!(
                forced_status(&map).unwrap_err().status,
                StatusCode::BAD_REQUEST,
                "{bad}"
            );
        }
    }
}
