//! Per-pod rate limiting shared by public and authenticated routes.

use std::{
    collections::HashMap,
    hash::{BuildHasher, Hash, RandomState},
    net::{IpAddr, SocketAddr},
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use axum::{
    extract::{ConnectInfo, MatchedPath, Request, State},
    http::{
        HeaderMap, HeaderName, Method, StatusCode,
        header::{ACCEPT, CACHE_CONTROL, CONTENT_TYPE, RETRY_AFTER, VARY},
    },
    middleware::Next,
    response::{Html, IntoResponse, Response},
};
use ipnet::IpNet;
use uuid::Uuid;

use crate::{
    auth::AuthSession,
    config::{
        ClientIpSource, LoginOptions, RateLimitBudget, RateLimitBudgets, RateLimitConfig,
        RateLimitMode,
    },
    router::CACHE_CONTROL_NO_STORE,
};

const MAX_RETRY_AFTER_SECS: u64 = 86_400;
const RATE_LIMITED_HEADER: &str = "x-ocg-rate-limited";
const REJECTION_VARY: &str = "accept, hx-request, sec-fetch-mode, x-ocg-fetch";

/// Per-pod limiter for all configured limits.
pub(crate) struct RateLimiter {
    epoch: Instant,
    ip_stores: [KeyedLimiter<IpAddr>; IpLimit::ALL.len()],
    mode: RateLimitMode,
    resolver: ClientIpResolver,
    user_stores: [KeyedLimiter<Uuid>; UserLimit::ALL.len()],
}

impl RateLimiter {
    /// Builds a limiter from validated configuration.
    pub(crate) fn new(cfg: &RateLimitConfig, now: Instant) -> Result<Self> {
        let resolver = ClientIpResolver::new(cfg)?;
        let ip_stores = IpLimit::ALL.map(|limit| {
            KeyedLimiter::new(limit.budget(&cfg.limits), StoreFullPolicy::AllowUntracked)
        });
        let user_stores = UserLimit::ALL
            .map(|limit| KeyedLimiter::new(limit.budget(&cfg.limits), StoreFullPolicy::Evict));
        Ok(Self {
            epoch: now,
            ip_stores,
            mode: cfg.mode,
            resolver,
            user_stores,
        })
    }

    fn check_ip(&self, limit: IpLimit, key: IpAddr, now: Instant) -> Verdict {
        self.verdict(self.ip_stores[limit as usize].acquire(key, elapsed_ns(self.epoch, now)))
    }

    fn check_user(&self, limit: UserLimit, user_id: Uuid, now: Instant) -> Verdict {
        self.verdict(self.user_stores[limit as usize].acquire(user_id, elapsed_ns(self.epoch, now)))
    }

    fn verdict(&self, decision: Decision) -> Verdict {
        match (decision, self.mode) {
            (Decision::Denied(retry_after), RateLimitMode::Enforce) => Verdict::Reject(retry_after),
            _ => Verdict::Allow,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Verdict {
    Allow,
    Reject(Duration),
}

#[derive(Clone, Copy)]
enum IpLimit {
    BadgeVerify,
    ExploreSearch,
    ExternalAuth,
    LogIn,
    PasswordReset,
    ResendVerification,
    SignUp,
    VerifyEmail,
    Views,
}

impl IpLimit {
    const ALL: [Self; 9] = [
        Self::BadgeVerify,
        Self::ExploreSearch,
        Self::ExternalAuth,
        Self::LogIn,
        Self::PasswordReset,
        Self::ResendVerification,
        Self::SignUp,
        Self::VerifyEmail,
        Self::Views,
    ];

    fn budget(self, budgets: &RateLimitBudgets) -> RateLimitBudget {
        match self {
            Self::BadgeVerify => budgets.badge_verify,
            Self::ExploreSearch => budgets.explore_search,
            Self::ExternalAuth => budgets.external_auth,
            Self::LogIn => budgets.log_in,
            Self::PasswordReset => budgets.password_reset,
            Self::ResendVerification => budgets.resend_verification,
            Self::SignUp => budgets.sign_up,
            Self::VerifyEmail => budgets.verify_email,
            Self::Views => budgets.views,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum UserLimit {
    CustomNotifications,
    ImageUploads,
    InboxMessages,
}

impl UserLimit {
    const ALL: [Self; 3] = [
        Self::CustomNotifications,
        Self::ImageUploads,
        Self::InboxMessages,
    ];

    fn budget(self, budgets: &RateLimitBudgets) -> RateLimitBudget {
        match self {
            Self::CustomNotifications => budgets.custom_notifications,
            Self::ImageUploads => budgets.image_uploads,
            Self::InboxMessages => budgets.inbox_messages,
        }
    }
}

#[derive(Clone, Copy)]
struct LimitedRoute<L> {
    limit: L,
    method: MethodKind,
    path: &'static str,
    login: Option<LoginKind>,
}

impl<L> LimitedRoute<L> {
    const fn new(limit: L, method: MethodKind, path: &'static str) -> Self {
        Self {
            limit,
            method,
            path,
            login: None,
        }
    }

    const fn with_login(mut self, login: LoginKind) -> Self {
        self.login = Some(login);
        self
    }
}

#[derive(Clone, Copy, Eq, PartialEq)]
enum MethodKind {
    Get,
    Post,
}

impl MethodKind {
    fn from_method(method: &Method) -> Option<Self> {
        match *method {
            Method::GET | Method::HEAD => Some(Self::Get),
            Method::POST => Some(Self::Post),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
enum LoginKind {
    Email,
    Github,
    Linkedin,
}

impl LoginKind {
    fn enabled(self, login: &LoginOptions) -> bool {
        match self {
            Self::Email => login.email,
            Self::Github => login.github,
            Self::Linkedin => login.linkedin,
        }
    }
}

const USER_ROUTES: [LimitedRoute<UserLimit>; 7] = [
    LimitedRoute::new(
        UserLimit::CustomNotifications,
        MethodKind::Post,
        "/dashboard/alliance/notifications",
    ),
    LimitedRoute::new(
        UserLimit::CustomNotifications,
        MethodKind::Post,
        "/dashboard/group/notifications",
    ),
    LimitedRoute::new(
        UserLimit::CustomNotifications,
        MethodKind::Post,
        "/dashboard/group/notifications/{event_id}",
    ),
    LimitedRoute::new(UserLimit::ImageUploads, MethodKind::Post, "/images"),
    LimitedRoute::new(
        UserLimit::InboxMessages,
        MethodKind::Post,
        "/dashboard/group/inbox/{inbox_conversation_id}/replies",
    ),
    LimitedRoute::new(
        UserLimit::InboxMessages,
        MethodKind::Post,
        "/dashboard/user/inbox/{inbox_conversation_id}/messages",
    ),
    LimitedRoute::new(
        UserLimit::InboxMessages,
        MethodKind::Post,
        "/{alliance}/event/{event_id}/contact",
    ),
];

const IP_ROUTES: [LimitedRoute<IpLimit>; 20] = [
    LimitedRoute::new(IpLimit::BadgeVerify, MethodKind::Post, "/badges/verify"),
    LimitedRoute::new(IpLimit::ExploreSearch, MethodKind::Get, "/explore"),
    LimitedRoute::new(
        IpLimit::ExploreSearch,
        MethodKind::Get,
        "/explore/events-section",
    ),
    LimitedRoute::new(
        IpLimit::ExploreSearch,
        MethodKind::Get,
        "/explore/events-results-section",
    ),
    LimitedRoute::new(
        IpLimit::ExploreSearch,
        MethodKind::Get,
        "/explore/events/search",
    ),
    LimitedRoute::new(
        IpLimit::ExploreSearch,
        MethodKind::Get,
        "/explore/groups-section",
    ),
    LimitedRoute::new(
        IpLimit::ExploreSearch,
        MethodKind::Get,
        "/explore/groups-results-section",
    ),
    LimitedRoute::new(
        IpLimit::ExploreSearch,
        MethodKind::Get,
        "/explore/groups/search",
    ),
    LimitedRoute::new(
        IpLimit::ExternalAuth,
        MethodKind::Get,
        "/log-in/oauth2/{provider}",
    )
    .with_login(LoginKind::Github),
    LimitedRoute::new(
        IpLimit::ExternalAuth,
        MethodKind::Get,
        "/log-in/oauth2/{provider}/callback",
    )
    .with_login(LoginKind::Github),
    LimitedRoute::new(
        IpLimit::ExternalAuth,
        MethodKind::Get,
        "/log-in/oidc/{provider}",
    )
    .with_login(LoginKind::Linkedin),
    LimitedRoute::new(
        IpLimit::ExternalAuth,
        MethodKind::Get,
        "/log-in/oidc/{provider}/callback",
    )
    .with_login(LoginKind::Linkedin),
    LimitedRoute::new(IpLimit::LogIn, MethodKind::Post, "/log-in").with_login(LoginKind::Email),
    LimitedRoute::new(IpLimit::PasswordReset, MethodKind::Post, "/forgot-password")
        .with_login(LoginKind::Email),
    LimitedRoute::new(
        IpLimit::ResendVerification,
        MethodKind::Post,
        "/resend-verification",
    )
    .with_login(LoginKind::Email),
    LimitedRoute::new(IpLimit::SignUp, MethodKind::Post, "/sign-up").with_login(LoginKind::Email),
    LimitedRoute::new(
        IpLimit::VerifyEmail,
        MethodKind::Get,
        "/verify-email/{code}",
    )
    .with_login(LoginKind::Email),
    LimitedRoute::new(
        IpLimit::Views,
        MethodKind::Post,
        "/alliances/{alliance_id}/views",
    ),
    LimitedRoute::new(IpLimit::Views, MethodKind::Post, "/events/{event_id}/views"),
    LimitedRoute::new(IpLimit::Views, MethodKind::Post, "/groups/{group_id}/views"),
];

fn route_limit<L: Copy>(
    routes: &[LimitedRoute<L>],
    method: &Method,
    path: &str,
    login: Option<&LoginOptions>,
) -> Option<L> {
    let method = MethodKind::from_method(method)?;
    routes
        .iter()
        .find(|route| {
            route.method == method
                && route.path == path
                && route
                    .login
                    .is_none_or(|kind| login.is_some_and(|options| kind.enabled(options)))
        })
        .map(|route| route.limit)
}

/// Applies per-user limits after authentication.
pub(crate) async fn limit_authenticated(
    State(limiter): State<Arc<RateLimiter>>,
    request: Request,
    next: Next,
) -> Response {
    let Some(limit) = request.extensions().get::<MatchedPath>().and_then(|path| {
        route_limit(
            USER_ROUTES.as_slice(),
            request.method(),
            path.as_str(),
            None,
        )
    }) else {
        return next.run(request).await;
    };
    let Some(user_id) = request
        .extensions()
        .get::<AuthSession>()
        .and_then(|session| session.user.as_ref())
        .map(|user| user.user_id)
    else {
        return next.run(request).await;
    };
    match limiter.check_user(limit, user_id, Instant::now()) {
        Verdict::Allow => next.run(request).await,
        Verdict::Reject(wait) => rejection(request.headers(), wait, "your account"),
    }
}

/// Applies public limits before session middleware.
pub(crate) async fn limit_public(
    State(state): State<Arc<PublicLimitState>>,
    request: Request,
    next: Next,
) -> Response {
    let Some(limit) = request.extensions().get::<MatchedPath>().and_then(|path| {
        route_limit(
            IP_ROUTES.as_slice(),
            request.method(),
            path.as_str(),
            Some(&state.login),
        )
    }) else {
        return next.run(request).await;
    };
    let peer = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ConnectInfo(addr)| addr.ip());
    let Some(client) = state.limiter.resolver.resolve(peer, request.headers()) else {
        return next.run(request).await;
    };
    match state.limiter.check_ip(limit, client, Instant::now()) {
        Verdict::Allow => next.run(request).await,
        Verdict::Reject(_) if matches!(limit, IpLimit::Views) => {
            StatusCode::NO_CONTENT.into_response()
        }
        Verdict::Reject(wait) => rejection(request.headers(), wait, "your network"),
    }
}

/// State required by the outer public-limit layer.
pub(crate) struct PublicLimitState {
    pub(crate) limiter: Arc<RateLimiter>,
    pub(crate) login: LoginOptions,
}

fn rejection(headers: &HeaderMap, retry_after: Duration, subject: &str) -> Response {
    let seconds = retry_after
        .as_secs()
        .saturating_add(u64::from(retry_after.subsec_nanos() > 0))
        .clamp(1, MAX_RETRY_AFTER_SECS);
    let minutes = seconds.div_ceil(60);
    let message = format!(
        "Too many requests from {subject}. Please wait {minutes} minute{} and try again.",
        if minutes == 1 { "" } else { "s" }
    );
    let common = [
        (RETRY_AFTER, seconds.to_string()),
        (CACHE_CONTROL, CACHE_CONTROL_NO_STORE.to_string()),
        (VARY, REJECTION_VARY.to_string()),
    ];
    let navigation = !header_true(headers, "hx-request")
        && !header_true(headers, "x-ocg-fetch")
        && headers
            .get("sec-fetch-mode")
            .is_none_or(|value| value.as_bytes().eq_ignore_ascii_case(b"navigate"))
        && headers
            .get(ACCEPT)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.split(',').any(|item| item.trim().starts_with("text/html")));
    if navigation {
        let html = format!(
            "<!doctype html><html><head><title>Too many requests</title></head><body><main><h1>Too many requests</h1><p>{message}</p></main></body></html>"
        );
        return (StatusCode::TOO_MANY_REQUESTS, common, Html(html)).into_response();
    }
    (
        StatusCode::TOO_MANY_REQUESTS,
        common,
        [
            (CONTENT_TYPE, "text/plain; charset=utf-8"),
            (HeaderName::from_static(RATE_LIMITED_HEADER), "true"),
        ],
        message,
    )
        .into_response()
}

fn header_true(headers: &HeaderMap, name: &str) -> bool {
    headers
        .get(name)
        .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"true"))
}

struct ClientIpResolver {
    header: Option<HeaderName>,
    source: ClientIpSource,
    trusted_proxies: Vec<IpNet>,
}

impl ClientIpResolver {
    fn new(cfg: &RateLimitConfig) -> Result<Self> {
        let header = cfg
            .client_ip
            .header
            .as_deref()
            .map(str::parse)
            .transpose()
            .context("invalid server.rate_limit.client_ip.header")?;
        let trusted_proxies = cfg
            .client_ip
            .trusted_proxies
            .iter()
            .map(|cidr| cidr.parse().with_context(|| format!("invalid trusted proxy {cidr}")))
            .collect::<Result<Vec<_>>>()?;
        if cfg.client_ip.source == ClientIpSource::Header && trusted_proxies.is_empty() {
            bail!("header client IP source requires at least one trusted proxy");
        }
        Ok(Self {
            header,
            source: cfg.client_ip.source,
            trusted_proxies,
        })
    }

    fn resolve(&self, peer: Option<IpAddr>, headers: &HeaderMap) -> Option<IpAddr> {
        let peer = peer?;
        if self.source == ClientIpSource::Peer {
            return Some(peer);
        }
        if !self.is_trusted(peer) {
            return None;
        }
        let value = headers.get(self.header.as_ref()?)?.to_str().ok()?;
        let mut candidate = peer;
        for item in value.split(',').rev() {
            let address = item.trim().parse().ok()?;
            candidate = address;
            if !self.is_trusted(address) {
                return Some(address);
            }
        }
        Some(candidate)
    }

    fn is_trusted(&self, address: IpAddr) -> bool {
        self.trusted_proxies.iter().any(|network| network.contains(&address))
    }
}

#[derive(Clone, Copy)]
enum StoreFullPolicy {
    AllowUntracked,
    Evict,
}

struct KeyedLimiter<K> {
    gcra: Gcra,
    entries: Mutex<HashMap<K, u64>>,
    hasher: RandomState,
    policy: StoreFullPolicy,
}

impl<K: Copy + Eq + Hash> KeyedLimiter<K> {
    const CAPACITY: usize = 50_000;

    fn new(budget: RateLimitBudget, policy: StoreFullPolicy) -> Self {
        Self {
            gcra: Gcra::new(budget),
            entries: Mutex::new(HashMap::new()),
            hasher: RandomState::new(),
            policy,
        }
    }

    fn acquire(&self, key: K, now: u64) -> Decision {
        let _shard_hint = self.hasher.hash_one(key);
        let mut entries = self.lock();
        let current = entries.get(&key).copied().unwrap_or(0);
        let next = match self.gcra.acquire(current, now) {
            Ok(next) => next,
            Err(wait) => return Decision::Denied(wait),
        };
        if !entries.contains_key(&key) && entries.len() >= Self::CAPACITY {
            entries.retain(|_, value| *value > now);
            if entries.len() >= Self::CAPACITY {
                match self.policy {
                    StoreFullPolicy::AllowUntracked => return Decision::Allowed,
                    StoreFullPolicy::Evict => {
                        if let Some(victim) =
                            entries.iter().min_by_key(|(_, value)| **value).map(|(key, _)| *key)
                        {
                            entries.remove(&victim);
                        }
                    }
                }
            }
        }
        entries.insert(key, next);
        Decision::Allowed
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<K, u64>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[derive(Clone, Copy)]
enum Decision {
    Allowed,
    Denied(Duration),
}

struct Gcra {
    interval_ns: u64,
    tolerance_ns: u64,
}

impl Gcra {
    fn new(budget: RateLimitBudget) -> Self {
        let burst = u64::from(budget.burst.max(1));
        let interval_ns = (budget.period_secs.saturating_mul(1_000_000_000) / burst).max(1);
        Self {
            interval_ns,
            tolerance_ns: interval_ns.saturating_mul(burst),
        }
    }

    fn acquire(&self, current: u64, now: u64) -> Result<u64, Duration> {
        let next = current.max(now).saturating_add(self.interval_ns);
        let ahead = next.saturating_sub(now);
        if ahead <= self.tolerance_ns {
            Ok(next)
        } else {
            Err(Duration::from_nanos(ahead - self.tolerance_ns))
        }
    }
}

fn elapsed_ns(epoch: Instant, now: Instant) -> u64 {
    u64::try_from(now.saturating_duration_since(epoch).as_nanos()).unwrap_or(u64::MAX)
}

/// Unsafe production rate-limit configuration.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum StartupWarning {
    Disabled,
    ObserveMode,
}

/// Returns a warning for disabled or observe-only limits on non-localhost HTTPS.
pub(crate) fn startup_warning(
    cfg: Option<&RateLimitConfig>,
    base_url: &str,
) -> Option<StartupWarning> {
    let url = reqwest::Url::parse(base_url).ok()?;
    if url.scheme() != "https"
        || matches!(
            url.host_str(),
            Some("localhost" | "127.0.0.1" | "::1") | None
        )
    {
        return None;
    }
    match cfg {
        None => Some(StartupWarning::Disabled),
        Some(cfg) if cfg.mode == RateLimitMode::Observe => Some(StartupWarning::ObserveMode),
        Some(_) => None,
    }
}

/// Builds the configured limiter, if enabled.
pub(crate) fn setup(cfg: Option<&RateLimitConfig>) -> Result<Option<Arc<RateLimiter>>> {
    cfg.map(|cfg| RateLimiter::new(cfg, Instant::now()).map(Arc::new))
        .transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{ClientIpConfig, RateLimitMode};

    fn config(mode: RateLimitMode) -> RateLimitConfig {
        let one = RateLimitBudget {
            burst: 1,
            period_secs: 60,
        };
        RateLimitConfig {
            client_ip: ClientIpConfig {
                header: None,
                source: ClientIpSource::Peer,
                trusted_proxies: vec![],
            },
            limits: RateLimitBudgets {
                badge_verify: one,
                custom_notifications: one,
                explore_search: one,
                external_auth: one,
                image_uploads: one,
                inbox_messages: one,
                log_in: one,
                log_in_failures: one,
                password_reset: one,
                resend_verification: one,
                sign_up: one,
                verify_email: one,
                views: one,
            },
            mode,
        }
    }

    #[test]
    fn per_user_limits_isolate_users_and_limit_kinds() {
        let limiter = RateLimiter::new(&config(RateLimitMode::Enforce), Instant::now()).unwrap();
        let first = Uuid::new_v4();
        let second = Uuid::new_v4();
        let now = Instant::now();
        assert_eq!(
            limiter.check_user(UserLimit::ImageUploads, first, now),
            Verdict::Allow
        );
        assert!(matches!(
            limiter.check_user(UserLimit::ImageUploads, first, now),
            Verdict::Reject(_)
        ));
        assert_eq!(
            limiter.check_user(UserLimit::ImageUploads, second, now),
            Verdict::Allow
        );
        assert_eq!(
            limiter.check_user(UserLimit::InboxMessages, first, now),
            Verdict::Allow
        );
    }

    #[test]
    fn observe_mode_never_rejects() {
        let limiter = RateLimiter::new(&config(RateLimitMode::Observe), Instant::now()).unwrap();
        let user = Uuid::new_v4();
        let now = Instant::now();
        assert_eq!(
            limiter.check_user(UserLimit::CustomNotifications, user, now),
            Verdict::Allow
        );
        assert_eq!(
            limiter.check_user(UserLimit::CustomNotifications, user, now),
            Verdict::Allow
        );
    }

    #[test]
    fn startup_warnings_only_cover_remote_https() {
        assert_eq!(
            startup_warning(None, "https://groups.example"),
            Some(StartupWarning::Disabled)
        );
        assert_eq!(
            startup_warning(
                Some(&config(RateLimitMode::Observe)),
                "https://groups.example"
            ),
            Some(StartupWarning::ObserveMode)
        );
        assert_eq!(startup_warning(None, "http://groups.example"), None);
        assert_eq!(startup_warning(None, "https://localhost:9000"), None);
    }

    #[test]
    fn authenticated_route_mapping_covers_fork_routes() {
        assert_eq!(
            route_limit(
                USER_ROUTES.as_slice(),
                &Method::POST,
                "/dashboard/alliance/notifications",
                None
            ),
            Some(UserLimit::CustomNotifications)
        );
        assert_eq!(
            route_limit(
                USER_ROUTES.as_slice(),
                &Method::POST,
                "/{alliance}/event/{event_id}/contact",
                None
            ),
            Some(UserLimit::InboxMessages)
        );
        assert_eq!(
            route_limit(USER_ROUTES.as_slice(), &Method::GET, "/images", None),
            None
        );
    }
}
