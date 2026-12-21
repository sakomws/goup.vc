//! Lightweight Zoom client for meeting operations.

use std::time::{Duration, Instant};

use anyhow::Result;
use base64::{Engine, engine::general_purpose::STANDARD as BASE64};
use chrono::{DateTime, Utc};
use percent_encoding::{NON_ALPHANUMERIC, utf8_percent_encode};
use reqwest::{Client as HttpClient, RequestBuilder, Response, StatusCode, header::HeaderMap};
use serde::{Deserialize, Serialize};
use serde_with::skip_serializing_none;
use tokio::{sync::Mutex, time::sleep};
use tracing::{debug, instrument, trace};

use crate::meetings::Meeting;
use ocg_core::config::MeetingsZoomConfig;

use super::MeetingProviderError;

/// Zoom client error code for "meeting does not exist".
pub const ZOOM_MEETING_NOT_FOUND: i32 = 3001;

/// Base URL for Zoom client v2.
const BASE_URL: &str = "https://api.zoom.us/v2";

/// Default retry delay when Zoom doesn't provide Retry-After header.
const DEFAULT_RATE_LIMIT_RETRY: Duration = Duration::from_mins(1);

/// Timeout for HTTP requests to Zoom API.
const HTTP_TIMEOUT: Duration = Duration::from_secs(20);

/// Maximum meeting duration in minutes.
const MAX_DURATION_MINUTES: i64 = 720;

/// Maximum number of characters included from an unparsed error response body.
const MAX_ERROR_BODY_SNIPPET_CHARS: usize = 200;

/// Minimum meeting duration in minutes.
const MIN_DURATION_MINUTES: i64 = 5;

/// Margin before token expiry to trigger refresh.
const TOKEN_EXPIRY_MARGIN: Duration = Duration::from_mins(5);

/// Minimum delay between Zoom HTTP requests.
const ZOOM_REQUEST_INTERVAL: Duration = Duration::from_secs(1);

/// Zoom OAuth token endpoint.
const ZOOM_TOKEN_URL: &str = "https://zoom.us/oauth/token";

/// Zoom client for meeting CRUD operations.
pub struct ZoomClient {
    cfg: MeetingsZoomConfig,
    http_client: HttpClient,

    next_request_at: Mutex<Option<Instant>>,
    token: Mutex<Option<CachedToken>>,
}

impl ZoomClient {
    /// Create a new Zoom client.
    pub fn new(cfg: MeetingsZoomConfig) -> Self {
        let http_client = HttpClient::builder()
            .timeout(HTTP_TIMEOUT)
            .build()
            .expect("failed to build http client");

        Self {
            cfg,
            http_client,
            next_request_at: Mutex::new(None),
            token: Mutex::new(None),
        }
    }

    /// Create a new meeting.
    #[instrument(skip(self, host_user_id, req), err)]
    pub async fn create_meeting(
        &self,
        host_user_id: &str,
        req: &CreateMeetingRequest,
    ) -> Result<ZoomMeeting, ZoomClientError> {
        trace!("zoom client: create meeting");

        let encoded_host_user_id = utf8_percent_encode(host_user_id, NON_ALPHANUMERIC).to_string();
        let url = format!("{BASE_URL}/users/{encoded_host_user_id}/meetings");
        let response = self
            .send_authenticated_request(|| self.http_client.post(&url).json(req))
            .await?;

        response
            .json()
            .await
            .map_err(|e| ZoomClientError::Network(e.to_string()))
    }

    /// Delete a meeting by ID.
    #[instrument(skip(self), err)]
    pub async fn delete_meeting(&self, meeting_id: i64) -> Result<(), ZoomClientError> {
        trace!("zoom client: delete meeting");

        let url = format!("{BASE_URL}/meetings/{meeting_id}");
        self.send_authenticated_request(|| self.http_client.delete(&url))
            .await?;

        Ok(())
    }

    /// End a meeting by ID.
    #[instrument(skip(self), err)]
    pub async fn end_meeting(&self, meeting_id: i64) -> Result<(), ZoomClientError> {
        trace!("zoom client: end meeting");

        let url = format!("{BASE_URL}/meetings/{meeting_id}/status");
        let req = UpdateMeetingStatusRequest { action: "end" };
        self.send_authenticated_request(|| self.http_client.put(&url).json(&req))
            .await?;

        Ok(())
    }

    /// Get a meeting by ID.
    #[instrument(skip(self), err)]
    pub async fn get_meeting(&self, meeting_id: i64) -> Result<ZoomMeeting, ZoomClientError> {
        trace!("zoom client: get meeting");

        let url = format!("{BASE_URL}/meetings/{meeting_id}");
        let response = self.send_authenticated_request(|| self.http_client.get(&url)).await?;

        response
            .json()
            .await
            .map_err(|e| ZoomClientError::Network(e.to_string()))
    }

    /// Update an existing meeting.
    #[instrument(skip(self, req), err)]
    pub async fn update_meeting(
        &self,
        meeting_id: i64,
        req: &UpdateMeetingRequest,
    ) -> Result<(), ZoomClientError> {
        trace!("zoom client: update meeting");

        let url = format!("{BASE_URL}/meetings/{meeting_id}");
        self.send_authenticated_request(|| self.http_client.patch(&url).json(req))
            .await?;

        Ok(())
    }

    /// Fetch a new access token from Zoom using server-to-server OAuth.
    #[instrument(skip(self), err)]
    async fn fetch_token(&self) -> Result<CachedToken, ZoomClientError> {
        trace!("zoom client: fetch token");

        // Setup credentials
        let credentials = format!("{}:{}", self.cfg.client_id, self.cfg.client_secret);
        let encoded = BASE64.encode(credentials.as_bytes());

        // Make the token request
        self.wait_for_request_slot().await;
        let response = self
            .http_client
            .post(ZOOM_TOKEN_URL)
            .header("Authorization", format!("Basic {encoded}"))
            .header("Content-Type", "application/x-www-form-urlencoded")
            .body(format!(
                "grant_type=account_credentials&account_id={}",
                self.cfg.account_id
            ))
            .send()
            .await
            .map_err(|e| ZoomClientError::Network(e.to_string()))?;

        // Classify token endpoint failures so bad credentials fail fast while transient outages retry
        if !response.status().is_success() {
            let retry_after = parse_retry_after(response.headers());
            let status = response.status();
            let body = response.text().await.unwrap_or_default();

            if status == StatusCode::TOO_MANY_REQUESTS {
                return Err(ZoomClientError::RateLimit { retry_after });
            }

            let detail = format_token_error(status, &body);
            if matches!(
                status,
                StatusCode::BAD_REQUEST | StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            ) {
                return Err(ZoomClientError::Credentials(detail));
            }

            return Err(ZoomClientError::Token(detail));
        }

        // Parse the token response
        let token_response: TokenResponse = response
            .json()
            .await
            .map_err(|e| ZoomClientError::Token(format!("invalid zoom token response: {e}")))?;
        let expires_at = Instant::now() + Duration::from_secs(token_response.expires_in);

        Ok(CachedToken {
            access_token: token_response.access_token,
            expires_at,
        })
    }

    /// Get a valid access token, fetching a new one if needed.
    async fn get_token(&self) -> Result<String, ZoomClientError> {
        // Check if we have a valid cached token
        let mut token_guard = self.token.lock().await;
        if let Some(ref cached) = *token_guard
            && Instant::now() + TOKEN_EXPIRY_MARGIN < cached.expires_at
        {
            return Ok(cached.access_token.clone());
        }

        // Fetch a new token
        let new_token = self.fetch_token().await?;
        let access_token = new_token.access_token.clone();
        *token_guard = Some(new_token);

        Ok(access_token)
    }

    /// Clear the cached token if it still matches the rejected token.
    async fn invalidate_token(&self, failed_token: &str) {
        let mut token_guard = self.token.lock().await;
        if token_guard
            .as_ref()
            .is_some_and(|cached| cached.access_token == failed_token)
        {
            *token_guard = None;
        }
    }

    /// Send an authenticated request, refreshing and retrying once after a 401.
    async fn send_authenticated_request(
        &self,
        build_request: impl Fn() -> RequestBuilder,
    ) -> Result<Response, ZoomClientError> {
        let mut retried = false;
        loop {
            let token = self.get_token().await?;
            self.wait_for_request_slot().await;
            let response = build_request()
                .bearer_auth(&token)
                .send()
                .await
                .map_err(|e| ZoomClientError::Network(e.to_string()))?;

            if response.status().is_success() {
                return Ok(response);
            }
            if response.status() == StatusCode::UNAUTHORIZED && !retried {
                let error: ZoomClientErrorResponse = response.json().await.unwrap_or_default();
                debug!(
                    code = error.code.unwrap_or_default(),
                    message = error.message.as_deref().unwrap_or_default(),
                    "zoom client: unauthorized response, invalidating token and retrying",
                );
                self.invalidate_token(&token).await;
                retried = true;
                continue;
            }
            return Err(ZoomClientError::from_response(response).await);
        }
    }

    /// Wait until the next Zoom HTTP request can start.
    async fn wait_for_request_slot(&self) {
        // Serialize slot checks so concurrent workers cannot race past the limit
        let mut next_request_at = self.next_request_at.lock().await;
        let now = Instant::now();

        // Wait for the current slot when another request was sent too recently
        if let Some(allowed_at) = *next_request_at
            && now < allowed_at
        {
            sleep(allowed_at - now).await;
        }

        // Reserve the following slot before releasing the lock
        *next_request_at = Some(Instant::now() + ZOOM_REQUEST_INTERVAL);
    }
}

/// Cached OAuth access token with expiry tracking.
struct CachedToken {
    access_token: String,
    expires_at: Instant,
}

/// Request to create a new meeting.
#[skip_serializing_none]
#[derive(Debug, Serialize)]
pub struct CreateMeetingRequest {
    #[serde(rename = "type")]
    pub meeting_type: i32,
    pub topic: String,

    pub default_password: Option<bool>,
    pub duration: Option<Minutes>,
    pub settings: Option<MeetingSettings>,
    pub start_time: Option<DateTime<Utc>>,
    pub timezone: Option<String>,
}

impl TryFrom<&Meeting> for CreateMeetingRequest {
    type Error = ZoomClientError;

    fn try_from(m: &Meeting) -> Result<Self, Self::Error> {
        Ok(Self {
            meeting_type: 2, // Scheduled meeting
            topic: m.topic.clone().unwrap_or_default(),

            default_password: Some(true),
            duration: m.duration.map(Minutes::try_from_duration).transpose()?,
            settings: Some(default_meeting_settings(m.recording_requested)),
            start_time: m.starts_at,
            timezone: m.timezone.clone(),
        })
    }
}

/// Meeting settings configuration.
#[skip_serializing_none]
#[derive(Clone, Debug, Default, Serialize)]
pub struct MeetingSettings {
    pub auto_recording: Option<String>,
    pub jbh_time: Option<i32>,
    pub join_before_host: Option<bool>,
    pub mute_upon_entry: Option<bool>,
    pub participant_video: Option<bool>,
    pub waiting_room: Option<bool>,
}

/// Duration in minutes for Zoom client.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Minutes(pub i64);

impl Minutes {
    /// Validate and convert a duration to minutes.
    fn try_from_duration(d: std::time::Duration) -> Result<Self, ZoomClientError> {
        let minutes = i64::try_from(d.as_secs() / 60).unwrap_or(i64::MAX);
        if !(MIN_DURATION_MINUTES..=MAX_DURATION_MINUTES).contains(&minutes) {
            return Err(ZoomClientError::InvalidDuration { minutes });
        }
        Ok(Self(minutes))
    }
}

/// Response from Zoom's OAuth token endpoint.
#[derive(Debug, Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: u64,
}

/// Request to update an existing meeting.
#[skip_serializing_none]
#[derive(Debug, Default, Serialize)]
pub struct UpdateMeetingRequest {
    pub duration: Option<Minutes>,
    pub settings: Option<MeetingSettings>,
    pub start_time: Option<DateTime<Utc>>,
    pub timezone: Option<String>,
    pub topic: Option<String>,
}

impl TryFrom<&Meeting> for UpdateMeetingRequest {
    type Error = ZoomClientError;

    fn try_from(m: &Meeting) -> Result<Self, Self::Error> {
        Ok(Self {
            duration: m.duration.map(Minutes::try_from_duration).transpose()?,
            settings: Some(default_meeting_settings(m.recording_requested)),
            start_time: m.starts_at,
            timezone: m.timezone.clone(),
            topic: m.topic.clone(),
        })
    }
}

/// Request to update a meeting status.
#[derive(Debug, Serialize)]
struct UpdateMeetingStatusRequest {
    action: &'static str,
}

/// Error types from Zoom client calls.
#[derive(Debug)]
pub enum ZoomClientError {
    /// Non-retryable client errors (4xx except 429).
    Client { code: i32, message: String },
    /// Non-retryable OAuth credential or app configuration errors.
    Credentials(String),
    /// Invalid meeting duration (too short or too long).
    InvalidDuration { minutes: i64 },
    /// Network or connection errors (retryable).
    Network(String),
    /// Rate limit exceeded (retryable after delay).
    RateLimit { retry_after: Duration },
    /// Server errors (5xx, retryable).
    Server { code: i32, message: String },
    /// Token fetch or API authentication errors (retryable).
    Token(String),
}

impl std::fmt::Display for ZoomClientError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Client { code, message } => {
                if *code == 0 {
                    write!(f, "zoom client client error: {message}")
                } else {
                    write!(f, "zoom client client error: {code} - {message}")
                }
            }
            Self::Credentials(msg) => write!(f, "zoom client credentials error: {msg}"),
            Self::InvalidDuration { minutes } => {
                write!(f, "invalid meeting duration: {minutes} minutes")
            }
            Self::Network(msg) => write!(f, "zoom client network error: {msg}"),
            Self::RateLimit { retry_after } => {
                write!(
                    f,
                    "zoom client rate limit exceeded (retry after {}s)",
                    retry_after.as_secs()
                )
            }
            Self::Server { code, message } => {
                if *code == 0 {
                    write!(f, "zoom client server error: {message}")
                } else {
                    write!(f, "zoom client server error: {code} - {message}")
                }
            }
            Self::Token(msg) => write!(f, "zoom client token error: {msg}"),
        }
    }
}

impl std::error::Error for ZoomClientError {}

impl From<ZoomClientError> for MeetingProviderError {
    fn from(e: ZoomClientError) -> Self {
        match e {
            ZoomClientError::Client { code, message } => {
                if code == ZOOM_MEETING_NOT_FOUND {
                    Self::NotFound
                } else if code == 0 {
                    Self::Client(message)
                } else {
                    Self::Client(format!("{code}: {message}"))
                }
            }
            ZoomClientError::Credentials(msg) => Self::Credentials(msg),
            ZoomClientError::InvalidDuration { minutes } => {
                Self::Client(format!("invalid meeting duration: {minutes} minutes"))
            }
            ZoomClientError::Network(msg) => Self::Network(msg),
            ZoomClientError::RateLimit { retry_after } => Self::RateLimit { retry_after },
            ZoomClientError::Server { code, message } => {
                if code == 0 {
                    Self::Server(message)
                } else {
                    Self::Server(format!("{code}: {message}"))
                }
            }
            ZoomClientError::Token(msg) => Self::Token(msg),
        }
    }
}

impl ZoomClientError {
    /// Create error from HTTP response status and body.
    async fn from_response(response: Response) -> Self {
        let retry_after = parse_retry_after(response.headers());
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        let parsed = serde_json::from_str::<ZoomClientErrorResponse>(&body).ok();
        let parsed_code = parsed.as_ref().and_then(|error| error.code).filter(|&code| code != 0);
        let parsed_message = parsed
            .as_ref()
            .and_then(|error| error.message.as_deref())
            .map(str::trim)
            .filter(|message| !message.is_empty());
        let (code, message) = if parsed_code.is_some() || parsed_message.is_some() {
            (
                parsed_code.unwrap_or(0),
                parsed_message.unwrap_or_default().to_string(),
            )
        } else {
            (0, format_http_status_fallback(status, &body))
        };

        if status == StatusCode::TOO_MANY_REQUESTS {
            Self::RateLimit { retry_after }
        } else if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
            let detail = match (parsed_code, parsed_message) {
                (Some(code), Some(message)) => format!("{code} - {message}"),
                (Some(code), None) => code.to_string(),
                (None, Some(message)) => message.to_string(),
                (None, None) => message,
            };
            Self::Token(detail)
        } else if status.is_client_error() {
            Self::Client { code, message }
        } else {
            Self::Server { code, message }
        }
    }
}

/// Error response from Zoom client (for deserialization).
#[derive(Debug, Default, Deserialize)]
struct ZoomClientErrorResponse {
    code: Option<i32>,
    message: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct ZoomOAuthErrorResponse {
    code: Option<i32>,
    error: Option<String>,
    error_description: Option<String>,
    message: Option<String>,
    reason: Option<String>,
}

/// Meeting response from Zoom client.
#[derive(Debug, Deserialize)]
pub struct ZoomMeeting {
    pub id: i64,
    pub join_url: String,
    pub password: Option<String>,
    pub status: Option<String>,
}

/// Returns the default settings applied to all meetings.
fn default_meeting_settings(recording_requested: Option<bool>) -> MeetingSettings {
    MeetingSettings {
        auto_recording: Some(if recording_requested.unwrap_or(true) {
            "cloud".to_string()
        } else {
            "none".to_string()
        }),
        jbh_time: Some(15),
        join_before_host: Some(true),
        mute_upon_entry: Some(true),
        participant_video: Some(false),
        waiting_room: Some(false),
    }
}

fn format_body_snippet(body: &str) -> String {
    let collapsed = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = collapsed.chars();
    let snippet: String = chars.by_ref().take(MAX_ERROR_BODY_SNIPPET_CHARS).collect();
    if chars.next().is_some() {
        format!("{snippet}...")
    } else {
        snippet
    }
}

fn format_http_status_fallback(status: StatusCode, body: &str) -> String {
    let snippet = format_body_snippet(body);
    if snippet.is_empty() {
        format!("HTTP {}", status.as_u16())
    } else {
        format!("HTTP {} - {snippet}", status.as_u16())
    }
}

fn format_token_error(status: StatusCode, body: &str) -> String {
    let status_code = status.as_u16();
    if let Ok(parsed) = serde_json::from_str::<ZoomOAuthErrorResponse>(body) {
        fn non_empty(value: Option<&str>) -> Option<&str> {
            value.map(str::trim).filter(|value| !value.is_empty())
        }
        let error = non_empty(parsed.error.as_deref());
        let detail = non_empty(parsed.reason.as_deref())
            .or_else(|| non_empty(parsed.error_description.as_deref()));
        match (error, detail) {
            (Some(error), Some(detail)) => {
                return format!("zoom token error (HTTP {status_code}): {error} - {detail}");
            }
            (Some(error), None) => {
                return format!("zoom token error (HTTP {status_code}): {error}");
            }
            (None, Some(detail)) => {
                return format!("zoom token error (HTTP {status_code}): {detail}");
            }
            (None, None) => {}
        }
        let code = parsed.code.filter(|&code| code != 0);
        let message = non_empty(parsed.message.as_deref());
        match (code, message) {
            (Some(code), Some(message)) => {
                return format!("zoom token error (HTTP {status_code}): {code} - {message}");
            }
            (Some(code), None) => {
                return format!("zoom token error (HTTP {status_code}): {code}");
            }
            (None, Some(message)) => {
                return format!("zoom token error (HTTP {status_code}): {message}");
            }
            (None, None) => {}
        }
    }
    let snippet = format_body_snippet(body);
    if snippet.is_empty() {
        format!("zoom token error (HTTP {status_code})")
    } else {
        format!("zoom token error (HTTP {status_code}): {snippet}")
    }
}

fn parse_retry_after(headers: &HeaderMap) -> Duration {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<u64>().ok())
        .map_or(DEFAULT_RATE_LIMIT_RETRY, Duration::from_secs)
}

#[cfg(test)]
mod tests {
    use reqwest::StatusCode;
    use serde_json::json;

    use crate::meetings::Meeting;

    use super::{CreateMeetingRequest, UpdateMeetingRequest, format_token_error};

    #[test]
    fn token_error_parses_zoom_oauth_reason() {
        let error = format_token_error(
            StatusCode::BAD_REQUEST,
            r#"{"error":"invalid_client","reason":"Invalid client credentials"}"#,
        );
        assert_eq!(
            error,
            "zoom token error (HTTP 400): invalid_client - Invalid client credentials"
        );
    }

    #[test]
    fn token_error_preserves_bounded_non_json_diagnostics() {
        let error = format_token_error(StatusCode::BAD_GATEWAY, " upstream gateway failed ");
        assert_eq!(
            error,
            "zoom token error (HTTP 502): upstream gateway failed"
        );
    }

    #[test]
    fn create_meeting_request_sets_cloud_recording_when_requested() {
        let request = CreateMeetingRequest::try_from(&Meeting {
            recording_requested: Some(true),
            ..Default::default()
        })
        .unwrap();

        assert_eq!(
            serde_json::to_value(request).unwrap()["settings"]["auto_recording"],
            json!("cloud")
        );
    }

    #[test]
    fn create_meeting_request_sets_cloud_recording_by_default() {
        let request = CreateMeetingRequest::try_from(&Meeting {
            recording_requested: None,
            ..Default::default()
        })
        .unwrap();

        assert_eq!(
            serde_json::to_value(request).unwrap()["settings"]["auto_recording"],
            json!("cloud")
        );
    }

    #[test]
    fn create_meeting_request_sets_no_recording_when_not_requested() {
        let request = CreateMeetingRequest::try_from(&Meeting {
            recording_requested: Some(false),
            ..Default::default()
        })
        .unwrap();

        assert_eq!(
            serde_json::to_value(request).unwrap()["settings"]["auto_recording"],
            json!("none")
        );
    }

    #[test]
    fn update_meeting_request_sets_cloud_recording_when_requested() {
        let request = UpdateMeetingRequest::try_from(&Meeting {
            recording_requested: Some(true),
            ..Default::default()
        })
        .unwrap();

        assert_eq!(
            serde_json::to_value(request).unwrap()["settings"]["auto_recording"],
            json!("cloud")
        );
    }

    #[test]
    fn update_meeting_request_sets_cloud_recording_by_default() {
        let request = UpdateMeetingRequest::try_from(&Meeting {
            recording_requested: None,
            ..Default::default()
        })
        .unwrap();

        assert_eq!(
            serde_json::to_value(request).unwrap()["settings"]["auto_recording"],
            json!("cloud")
        );
    }

    #[test]
    fn update_meeting_request_sets_no_recording_when_not_requested() {
        let request = UpdateMeetingRequest::try_from(&Meeting {
            recording_requested: Some(false),
            ..Default::default()
        })
        .unwrap();

        assert_eq!(
            serde_json::to_value(request).unwrap()["settings"]["auto_recording"],
            json!("none")
        );
    }
}
