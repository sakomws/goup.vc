//! Configuration management for the OCG server.
//!
//! This module handles loading and parsing configuration from multiple sources using
//! Figment. Configuration can be provided via:
//!
//! - YAML configuration file
//! - Environment variables (with OCG_ prefix)

use std::{
    collections::{HashMap, HashSet},
    net::SocketAddr,
    path::PathBuf,
};

use anyhow::{Result, bail};
use deadpool_postgres::Config as DbConfig;
use figment::{
    Figment,
    providers::{Env, Format, Serialized, Yaml},
};
use garde::rules::email::parse_email;
use serde::{Deserialize, Serialize};
use tracing::instrument;

use crate::types::payments::{PaymentMode, PaymentProvider};

/// Root configuration structure for the OCG server.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Config {
    /// Database configuration.
    pub db: DbConfig,
    /// Email configuration.
    pub email: EmailConfig,
    /// Image storage configuration.
    pub images: ImageStorageConfig,
    /// Logging configuration.
    pub log: LogConfig,
    /// Optional internal Prometheus metrics listener.
    pub metrics: Option<MetricsConfig>,
    /// HTTP server configuration.
    pub server: HttpServerConfig,

    /// Meetings configuration.
    pub meetings: Option<MeetingsConfig>,
    /// Payments configuration.
    pub payments: Option<PaymentsConfig>,
    /// Recording publishing configuration.
    pub recording_publishing: Option<RecordingPublishingConfig>,
    /// External partner integrations.
    pub integrations: Option<IntegrationsConfig>,
    /// Optional Redis-backed realtime delivery.
    pub redis: Option<RedisConfig>,
}

impl Config {
    /// Creates a new Config instance from available configuration sources.
    ///
    /// Configuration is loaded in the following order (later sources override):
    ///
    /// 1. Default values
    /// 2. Optional YAML configuration file
    /// 3. Environment variables with OCG_ prefix
    #[instrument(err)]
    pub fn new(config_file: Option<&PathBuf>) -> Result<Self> {
        let mut figment = Figment::new()
            .merge(Serialized::default("log.format", "json"))
            .merge(Serialized::default("images.provider", "db"))
            .merge(Serialized::default("server.addr", "127.0.0.1:9000"));

        if let Some(config_file) = config_file {
            figment = figment.merge(Yaml::file(config_file));
        }

        let cfg: Self = figment
            .merge(Env::prefixed("OCG_").split("__"))
            .extract()
            .map_err(anyhow::Error::from)?;

        cfg.validate()?;

        Ok(cfg)
    }

    /// Validate configuration consistency after loading from all sources.
    fn validate(&self) -> Result<()> {
        if let Some(meetings_cfg) = &self.meetings
            && let Some(google_cfg) = &meetings_cfg.google_meet
        {
            google_cfg.validate()?;
        }

        if let Some(meetings_cfg) = &self.meetings
            && let Some(zoom_cfg) = &meetings_cfg.zoom
        {
            zoom_cfg.validate()?;
        }

        if let Some(payments_cfg) = &self.payments {
            payments_cfg.validate()?;
        }

        if let Some(recording_publishing_cfg) = &self.recording_publishing {
            recording_publishing_cfg.validate()?;
        }

        if let Some(integrations_cfg) = &self.integrations {
            integrations_cfg.validate()?;
        }

        if let Some(metrics_cfg) = &self.metrics
            && metrics_addr_conflicts_with_server_addr(&self.server.addr, metrics_cfg.addr)
        {
            bail!("metrics.addr cannot conflict with server.addr");
        }

        if let Some(rate_limit_cfg) = &self.server.rate_limit {
            rate_limit_cfg.validate()?;
        }

        Ok(())
    }
}

/// Configuration for the optional internal Prometheus listener.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct MetricsConfig {
    /// Socket address serving the internal `/metrics` endpoint.
    pub addr: SocketAddr,
}

fn metrics_addr_conflicts_with_server_addr(server_addr: &str, metrics_addr: SocketAddr) -> bool {
    if metrics_addr.port() == 0 {
        return false;
    }
    if let Ok(server_addr) = server_addr.parse::<SocketAddr>() {
        return server_addr.port() == metrics_addr.port()
            && (server_addr.ip() == metrics_addr.ip()
                || server_addr.ip().is_unspecified()
                || metrics_addr.ip().is_unspecified()
                || (server_addr.ip().is_loopback() && metrics_addr.ip().is_loopback()));
    }
    server_addr
        .rsplit_once(':')
        .and_then(|(_, port)| port.parse::<u16>().ok())
        .is_some_and(|port| port == metrics_addr.port())
}

/// Configuration for external partner integrations.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct IntegrationsConfig {
    /// You.com event discovery configuration.
    pub you_com: Option<YouComConfig>,
}

/// Redis connection configuration for optional realtime delivery.
///
/// Set `OCG_REDIS__URL` to enable Redis Pub/Sub-backed WebSocket notifications.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RedisConfig {
    /// Redis connection URL.
    pub url: String,
}

impl IntegrationsConfig {
    fn validate(&self) -> Result<()> {
        if let Some(you_com) = &self.you_com {
            you_com.validate()?;
        }
        Ok(())
    }
}

/// Configuration for You.com event discovery.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct YouComConfig {
    /// Enables the event discovery worker.
    #[serde(default)]
    pub enabled: bool,
    /// Secret API key. Set this through `OCG_INTEGRATIONS__YOU_COM__API_KEY`.
    pub api_key: String,
    /// Search endpoint, allowing API-version changes without source changes.
    #[serde(default = "default_you_com_search_url")]
    pub search_url: String,
    /// Request crawled HTML for web search results.
    #[serde(default = "default_you_com_livecrawl")]
    pub livecrawl: bool,
    /// Maximum web results to crawl for each discovery query.
    #[serde(default = "default_you_com_livecrawl_count")]
    pub livecrawl_count: u8,
    /// Maximum seconds You.com may spend crawling each result.
    #[serde(default = "default_you_com_livecrawl_timeout_secs")]
    pub livecrawl_timeout_secs: u8,
    /// IANA timezone used to schedule the daily discovery run.
    #[serde(default = "default_baku_timezone")]
    pub schedule_timezone: String,
    /// Hour of the daily discovery run in the configured timezone.
    #[serde(default = "default_baku_schedule_hour")]
    pub schedule_hour: u8,
}

impl YouComConfig {
    fn validate(&self) -> Result<()> {
        if self.enabled && self.api_key.trim().is_empty() {
            bail!("integrations.you_com.api_key is required when You.com is enabled");
        }
        if self.schedule_hour > 23 {
            bail!("integrations.you_com.schedule_hour must be between 0 and 23");
        }
        self.search_url
            .parse::<reqwest::Url>()
            .map_err(|err| anyhow::anyhow!("invalid integrations.you_com.search_url: {err}"))?;
        if self.livecrawl_count == 0 || self.livecrawl_count > 10 {
            bail!("integrations.you_com.livecrawl_count must be between 1 and 10");
        }
        if self.livecrawl_timeout_secs == 0 || self.livecrawl_timeout_secs > 60 {
            bail!("integrations.you_com.livecrawl_timeout_secs must be between 1 and 60");
        }
        self.schedule_timezone.parse::<chrono_tz::Tz>().map_err(|err| {
            anyhow::anyhow!("invalid integrations.you_com.schedule_timezone: {err}")
        })?;
        Ok(())
    }
}

fn default_you_com_search_url() -> String {
    "https://api.you.com/v1/search".into()
}

const fn default_you_com_livecrawl() -> bool {
    true
}

const fn default_you_com_livecrawl_count() -> u8 {
    10
}

const fn default_you_com_livecrawl_timeout_secs() -> u8 {
    10
}

fn default_baku_timezone() -> String {
    "Asia/Baku".into()
}

const fn default_baku_schedule_hour() -> u8 {
    9
}

/// Email configuration.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct EmailConfig {
    /// Sender email address.
    pub from_address: String,
    /// Sender display name.
    pub from_name: String,
    /// SMTP server configuration.
    pub smtp: SmtpConfig,

    /// Optional whitelist of allowed recipient email addresses for
    /// development environments. If not present, all recipients are
    /// allowed. If present and empty, none are allowed.
    pub rcpts_whitelist: Option<Vec<String>>,
}

/// Image storage configuration.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum ImageStorageConfig {
    /// Store images within the main `PostgreSQL` database.
    Db,
    /// Store images on an S3-compatible object storage service.
    S3(ImageStorageConfigS3),
}

/// Configuration for S3-compatible image storage providers.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ImageStorageConfigS3 {
    /// Access key identifier used for authentication.
    pub access_key_id: String,
    /// Bucket name where images will be stored.
    pub bucket: String,
    /// Region used for the S3-compatible service.
    pub region: String,
    /// Secret access key used for authentication.
    pub secret_access_key: String,

    /// Optional custom endpoint to support non-AWS providers.
    pub endpoint: Option<String>,
    /// Use path-style requests for compatibility with certain providers.
    pub force_path_style: Option<bool>,
}

/// Meetings configuration (multiple providers supported).
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct MeetingsConfig {
    /// Google Meet provider configuration.
    pub google_meet: Option<MeetingsGoogleMeetConfig>,
    /// Zoom provider configuration.
    pub zoom: Option<MeetingsZoomConfig>,
}

impl MeetingsConfig {
    /// Check if at least one meetings provider is enabled.
    pub fn meetings_enabled(&self) -> bool {
        self.zoom.as_ref().is_some_and(|z| z.enabled)
            || self.google_meet.as_ref().is_some_and(|g| g.enabled)
    }
}

/// Google Meet configuration.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct MeetingsGoogleMeetConfig {
    /// Google Calendar identifier where events with Meet links are created.
    pub calendar_id: String,
    /// OAuth client identifier.
    pub client_id: String,
    /// OAuth client secret.
    pub client_secret: String,
    /// Whether this provider is enabled.
    pub enabled: bool,
    /// Maximum number of participants allowed in a meeting.
    pub max_participants: i32,
    /// OAuth refresh token for the admin calendar account.
    pub refresh_token: String,
}

impl MeetingsGoogleMeetConfig {
    /// Validate Google Meet configuration.
    fn validate(&self) -> Result<()> {
        if !self.enabled {
            return Ok(());
        }

        if self.calendar_id.trim().is_empty() {
            bail!("meetings.google_meet.calendar_id cannot be empty when google_meet is enabled");
        }

        if self.client_id.trim().is_empty() {
            bail!("meetings.google_meet.client_id cannot be empty when google_meet is enabled");
        }

        if self.client_secret.trim().is_empty() {
            bail!("meetings.google_meet.client_secret cannot be empty when google_meet is enabled");
        }

        if self.refresh_token.trim().is_empty() {
            bail!("meetings.google_meet.refresh_token cannot be empty when google_meet is enabled");
        }

        if self.max_participants < 1 {
            bail!("meetings.google_meet.max_participants must be >= 1");
        }

        Ok(())
    }
}

/// Zoom meetings configuration.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct MeetingsZoomConfig {
    /// Zoom account identifier.
    pub account_id: String,
    /// OAuth client identifier.
    pub client_id: String,
    /// OAuth client secret.
    pub client_secret: String,
    /// Whether this provider is enabled.
    pub enabled: bool,
    /// Pool of Zoom users used as meeting hosts.
    pub host_pool_users: Vec<String>,
    /// Maximum number of participants allowed in a meeting (Zoom plan limit).
    pub max_participants: i32,
    /// Maximum overlapping meetings allowed for each Zoom host user.
    pub max_simultaneous_meetings_per_host: i32,
    /// Webhook secret token for signature verification.
    pub webhook_secret_token: String,
}

impl MeetingsZoomConfig {
    /// Validate Zoom meetings configuration.
    fn validate(&self) -> Result<()> {
        // If Zoom meetings are not enabled, skip validation.
        if !self.enabled {
            return Ok(());
        }

        // Validate max overlapping meetings allowed for each host.
        if self.max_simultaneous_meetings_per_host < 1 {
            bail!("meetings.zoom.max_simultaneous_meetings_per_host must be >= 1");
        }

        // Validate that the user pool is not empty and contains valid, unique email addresses.
        let mut seen = HashSet::new();
        if self.host_pool_users.is_empty() {
            bail!("meetings.zoom.host_pool_users cannot be empty when zoom is enabled");
        }
        for email in &self.host_pool_users {
            if email.trim().is_empty() {
                bail!("meetings.zoom.host_pool_users cannot contain empty values");
            }

            parse_email(email).map_err(|err| {
                anyhow::anyhow!("meetings.zoom.host_pool_users has invalid email '{email}': {err}")
            })?;

            let normalized = email.to_lowercase();
            if !seen.insert(normalized) {
                bail!("meetings.zoom.host_pool_users contains duplicate email '{email}'");
            }
        }

        Ok(())
    }
}

/// Recording publishing configuration.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct RecordingPublishingConfig {
    /// `YouTube` publishing configuration.
    pub youtube: Option<RecordingPublishingYouTubeConfig>,
}

impl RecordingPublishingConfig {
    /// Validate recording publishing configuration.
    fn validate(&self) -> Result<()> {
        if let Some(youtube_cfg) = &self.youtube {
            youtube_cfg.validate()?;
        }

        Ok(())
    }
}

/// `YouTube` video visibility.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum YouTubeVideoVisibility {
    /// Video is visible only to the channel owner.
    Private,
    /// Video is visible only to people with the link.
    #[default]
    Unlisted,
    /// Video is visible publicly on the channel.
    Public,
}

impl std::fmt::Display for YouTubeVideoVisibility {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Private => write!(f, "private"),
            Self::Unlisted => write!(f, "unlisted"),
            Self::Public => write!(f, "public"),
        }
    }
}

/// `YouTube` recording publishing configuration.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct RecordingPublishingYouTubeConfig {
    /// OAuth client identifier.
    pub client_id: String,
    /// OAuth client secret.
    pub client_secret: String,
    /// Optional Google Drive folder ID to limit recording searches.
    pub drive_folder_id: Option<String>,
    /// Whether `YouTube` auto-publishing is enabled.
    pub enabled: bool,
    /// Minutes after meeting end before checking for a recording.
    pub publish_delay_minutes: i64,
    /// Minutes to wait before checking again when no recording is found.
    pub retry_delay_minutes: i64,
    /// OAuth refresh token with Drive read and `YouTube` upload scopes.
    pub refresh_token: String,
    /// Visibility for uploaded videos.
    pub visibility: YouTubeVideoVisibility,
}

impl RecordingPublishingYouTubeConfig {
    /// Validate `YouTube` publishing configuration.
    fn validate(&self) -> Result<()> {
        if !self.enabled {
            return Ok(());
        }

        if self.client_id.trim().is_empty() {
            bail!(
                "recording_publishing.youtube.client_id cannot be empty when youtube publishing is enabled"
            );
        }

        if self.client_secret.trim().is_empty() {
            bail!(
                "recording_publishing.youtube.client_secret cannot be empty when youtube publishing is enabled"
            );
        }

        if self.refresh_token.trim().is_empty() {
            bail!(
                "recording_publishing.youtube.refresh_token cannot be empty when youtube publishing is enabled"
            );
        }

        if let Some(drive_folder_id) = &self.drive_folder_id
            && drive_folder_id.trim().is_empty()
        {
            bail!("recording_publishing.youtube.drive_folder_id cannot be empty when provided");
        }

        if self.publish_delay_minutes < 0 {
            bail!("recording_publishing.youtube.publish_delay_minutes must be >= 0");
        }

        if self.retry_delay_minutes < 1 {
            bail!("recording_publishing.youtube.retry_delay_minutes must be >= 1");
        }

        Ok(())
    }
}

/// Payments configuration for the single active provider.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(tag = "provider", rename_all = "snake_case")]
pub enum PaymentsConfig {
    /// Stripe payments configuration.
    Stripe(PaymentsStripeConfig),
}

impl PaymentsConfig {
    /// Return the configured payments provider.
    pub fn provider(&self) -> PaymentProvider {
        match self {
            Self::Stripe(_) => PaymentProvider::Stripe,
        }
    }

    /// Platform application fee in basis points for Stripe ticket sales.
    pub fn platform_fee_bps(&self) -> i32 {
        match self {
            Self::Stripe(cfg) => cfg.platform_fee_bps.max(0),
        }
    }

    /// Validate the configured payments provider.
    fn validate(&self) -> Result<()> {
        match self {
            Self::Stripe(cfg) => cfg.validate(),
        }
    }
}

/// Stripe payments configuration.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct PaymentsStripeConfig {
    /// Mode used for the configured keys.
    ///
    /// Use `test` with Stripe test keys and webhook secret during development.
    /// Use `live` only for real payments in production environments.
    pub mode: PaymentMode,
    /// Stripe publishable key used by the frontend.
    pub publishable_key: String,
    /// Stripe secret key used by the backend.
    pub secret_key: String,
    /// Stripe webhook secret used for signature verification.
    pub webhook_secret: String,
    /// Application fee in basis points taken from each Stripe ticket sale.
    #[serde(default)]
    pub platform_fee_bps: i32,
    /// Whether Stripe Checkout should calculate tax automatically.
    #[serde(default)]
    pub automatic_tax: bool,
    /// Whether Stripe Checkout should create a customer invoice.
    #[serde(default)]
    pub create_invoices: bool,
}

impl PaymentsStripeConfig {
    /// Validate Stripe payments configuration.
    fn validate(&self) -> Result<()> {
        if self.publishable_key.trim().is_empty() {
            bail!("payments.publishable_key cannot be empty");
        }

        if self.secret_key.trim().is_empty() {
            bail!("payments.secret_key cannot be empty");
        }

        if self.webhook_secret.trim().is_empty() {
            bail!("payments.webhook_secret cannot be empty");
        }

        if self.platform_fee_bps < 0 || self.platform_fee_bps > 10_000 {
            bail!("payments.platform_fee_bps must be between 0 and 10000");
        }

        Ok(())
    }
}

/// SMTP server configuration.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct SmtpConfig {
    /// SMTP server hostname.
    pub host: String,
    /// SMTP server port.
    pub port: u16,
    /// SMTP username.
    pub username: String,
    /// SMTP password.
    pub password: String,
}

/// Logging configuration.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct LogConfig {
    /// Log output format.
    pub format: LogFormat,
}

/// Supported log output formats.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogFormat {
    /// JSON log format.
    Json,
    /// Human-readable log format.
    Pretty,
}

/// HTTP server configuration settings.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct HttpServerConfig {
    /// The address the HTTP server will listen on.
    pub addr: String,
    /// Base URL for the server.
    pub base_url: String,
    /// Disable referer header validation for image endpoints.
    pub disable_referer_checks: bool,
    /// Login options configuration.
    pub login: LoginOptions,
    /// `OAuth2` providers configuration.
    pub oauth2: OAuth2Config,
    /// OIDC providers configuration.
    pub oidc: OidcConfig,

    /// Optional cookie configuration.
    pub cookie: Option<CookieConfig>,
    /// Optional per-pod rate limiting for public and authenticated routes.
    pub rate_limit: Option<RateLimitConfig>,
    /// Optional list of hostnames that should redirect to `base_url`.
    pub redirect_hosts: Option<Vec<String>>,
}

/// Rate limiting configuration.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct RateLimitConfig {
    /// How client addresses are resolved for public limits.
    pub client_ip: ClientIpConfig,
    /// Effective budgets, with defaults for omitted entries.
    #[serde(default)]
    pub limits: RateLimitBudgets,
    /// Whether over-limit requests are observed or rejected.
    #[serde(default)]
    pub mode: RateLimitMode,
}

impl RateLimitConfig {
    fn validate(&self) -> Result<()> {
        if self.client_ip.source == ClientIpSource::Header
            && self.client_ip.header.as_deref().is_none_or(str::is_empty)
        {
            bail!("server.rate_limit.client_ip.header is required when source is header");
        }
        for (name, budget) in self.limits.entries() {
            if !(1..=100_000).contains(&budget.burst) {
                bail!("server.rate_limit.limits.{name}.burst must be between 1 and 100000");
            }
            if !(1..=86_400).contains(&budget.period_secs) {
                bail!("server.rate_limit.limits.{name}.period_secs must be between 1 and 86400");
            }
        }
        Ok(())
    }
}

/// Client-address resolution for public rate limits.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct ClientIpConfig {
    /// Header name used when `source` is `header`.
    pub header: Option<String>,
    /// Address source.
    pub source: ClientIpSource,
    /// Proxy CIDRs trusted to supply the configured header.
    #[serde(default)]
    pub trusted_proxies: Vec<String>,
}

/// Source of the client address used by public limits.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientIpSource {
    /// Use the TCP peer address.
    Peer,
    /// Use a forwarding header from a trusted peer.
    Header,
}

/// Observe or enforce configured limits.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RateLimitMode {
    /// Count would-be rejections but allow them.
    #[default]
    Observe,
    /// Reject requests over budget.
    Enforce,
}

/// One token-bucket budget.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub struct RateLimitBudget {
    /// Maximum burst size.
    pub burst: u32,
    /// Refill period in seconds.
    pub period_secs: u64,
}

/// Budgets for all public and authenticated limits.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct RateLimitBudgets {
    pub badge_verify: RateLimitBudget,
    pub custom_notifications: RateLimitBudget,
    pub explore_search: RateLimitBudget,
    pub external_auth: RateLimitBudget,
    pub image_uploads: RateLimitBudget,
    pub inbox_messages: RateLimitBudget,
    pub log_in: RateLimitBudget,
    pub log_in_failures: RateLimitBudget,
    pub password_reset: RateLimitBudget,
    pub resend_verification: RateLimitBudget,
    pub sign_up: RateLimitBudget,
    pub verify_email: RateLimitBudget,
    pub views: RateLimitBudget,
}

impl RateLimitBudgets {
    fn entries(&self) -> [(&'static str, RateLimitBudget); 13] {
        [
            ("badge_verify", self.badge_verify),
            ("custom_notifications", self.custom_notifications),
            ("explore_search", self.explore_search),
            ("external_auth", self.external_auth),
            ("image_uploads", self.image_uploads),
            ("inbox_messages", self.inbox_messages),
            ("log_in", self.log_in),
            ("log_in_failures", self.log_in_failures),
            ("password_reset", self.password_reset),
            ("resend_verification", self.resend_verification),
            ("sign_up", self.sign_up),
            ("verify_email", self.verify_email),
            ("views", self.views),
        ]
    }
}

impl Default for RateLimitBudgets {
    fn default() -> Self {
        const fn budget(burst: u32, period_secs: u64) -> RateLimitBudget {
            RateLimitBudget { burst, period_secs }
        }
        Self {
            badge_verify: budget(30, 300),
            custom_notifications: budget(10, 3_600),
            explore_search: budget(300, 150),
            external_auth: budget(300, 150),
            image_uploads: budget(60, 600),
            inbox_messages: budget(60, 900),
            log_in: budget(300, 300),
            log_in_failures: budget(10, 900),
            password_reset: budget(30, 900),
            resend_verification: budget(30, 900),
            sign_up: budget(30, 900),
            verify_email: budget(60, 900),
            views: budget(300, 60),
        }
    }
}

/// Cookie settings configuration.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
pub struct CookieConfig {
    /// Whether cookies should be secure (HTTPS only).
    pub secure: Option<bool>,
}

/// Login options enabled for the server.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct LoginOptions {
    /// Enable email login.
    pub email: bool,
    /// Enable GitHub login.
    pub github: bool,
    /// Enable `LinkedIn` login.
    pub linkedin: bool,
}

/// Type alias for the `OAuth2` configuration section.
pub type OAuth2Config = HashMap<OAuth2Provider, OAuth2ProviderConfig>;

/// Supported `OAuth2` providers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OAuth2Provider {
    /// GitHub as an `OAuth2` provider.
    GitHub,
}

/// `OAuth2` provider configuration.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct OAuth2ProviderConfig {
    /// Authorization endpoint URL.
    pub auth_url: String,
    /// `OAuth2` client ID.
    pub client_id: String,
    /// `OAuth2` client secret.
    pub client_secret: String,
    /// Redirect URI after authentication.
    pub redirect_uri: String,
    /// Scopes requested from the provider.
    pub scopes: Vec<String>,
    /// Token endpoint URL.
    pub token_url: String,
}

/// Type alias for the OIDC configuration section.
pub type OidcConfig = HashMap<OidcProvider, OidcProviderConfig>;

/// Supported OIDC providers.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OidcProvider {
    /// `LinkedIn` as an OIDC provider.
    LinkedIn,
}

/// OIDC provider configuration.
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct OidcProviderConfig {
    /// OIDC client ID.
    pub client_id: String,
    /// OIDC client secret.
    pub client_secret: String,
    /// OIDC issuer URL.
    pub issuer_url: String,
    /// Redirect URI after authentication.
    pub redirect_uri: String,
    /// Scopes requested from the provider.
    pub scopes: Vec<String>,
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;

    use super::{
        ClientIpConfig, ClientIpSource, RateLimitBudget, RateLimitBudgets, RateLimitConfig,
        RateLimitMode, RecordingPublishingYouTubeConfig, YouTubeVideoVisibility,
        metrics_addr_conflicts_with_server_addr,
    };

    #[test]
    fn metrics_listener_rejects_overlapping_public_address() {
        assert!(metrics_addr_conflicts_with_server_addr(
            "0.0.0.0:9000",
            "127.0.0.1:9000".parse::<SocketAddr>().unwrap()
        ));
    }

    #[test]
    fn metrics_listener_accepts_distinct_port() {
        assert!(!metrics_addr_conflicts_with_server_addr(
            "0.0.0.0:9000",
            "127.0.0.1:9090".parse::<SocketAddr>().unwrap()
        ));
    }

    #[test]
    fn rate_limit_defaults_include_authenticated_budgets() {
        let budgets = RateLimitBudgets::default();
        assert_eq!(
            budgets.custom_notifications,
            RateLimitBudget {
                burst: 10,
                period_secs: 3_600
            }
        );
        assert_eq!(
            budgets.image_uploads,
            RateLimitBudget {
                burst: 60,
                period_secs: 600
            }
        );
        assert_eq!(
            budgets.inbox_messages,
            RateLimitBudget {
                burst: 60,
                period_secs: 900
            }
        );
    }

    #[test]
    fn rate_limit_rejects_invalid_authenticated_budget() {
        let mut limits = RateLimitBudgets::default();
        limits.image_uploads.burst = 0;
        let cfg = RateLimitConfig {
            client_ip: ClientIpConfig {
                header: None,
                source: ClientIpSource::Peer,
                trusted_proxies: vec![],
            },
            limits,
            mode: RateLimitMode::Enforce,
        };
        assert_eq!(
            cfg.validate().unwrap_err().to_string(),
            "server.rate_limit.limits.image_uploads.burst must be between 1 and 100000"
        );
    }

    #[test]
    fn youtube_publishing_validation_skips_disabled_config() {
        let cfg = RecordingPublishingYouTubeConfig {
            client_id: String::new(),
            client_secret: String::new(),
            drive_folder_id: None,
            enabled: false,
            publish_delay_minutes: 30,
            refresh_token: String::new(),
            retry_delay_minutes: 15,
            visibility: YouTubeVideoVisibility::Unlisted,
        };

        assert!(cfg.validate().is_ok());
    }

    #[test]
    fn youtube_publishing_validation_requires_credentials_when_enabled() {
        let cfg = RecordingPublishingYouTubeConfig {
            client_id: String::new(),
            client_secret: "secret".to_string(),
            drive_folder_id: None,
            enabled: true,
            publish_delay_minutes: 30,
            refresh_token: "refresh".to_string(),
            retry_delay_minutes: 15,
            visibility: YouTubeVideoVisibility::Unlisted,
        };

        assert!(cfg.validate().is_err());
    }
}
