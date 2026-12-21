use anyhow::anyhow;
use axum::{
    body::{Body, to_bytes},
    http::{HeaderValue, StatusCode, Uri, header::LOCATION},
};
use tower::ServiceExt;

use crate::{
    config::HttpServerConfig, db::mock::MockDB, handlers::tests::*,
    services::notifications::MockNotificationsManager,
};

use super::*;

#[test]
fn test_hsts_base_url_scheme_detection() {
    assert!(is_https_base_url("https://example.test"));
    assert!(is_https_base_url("HTTPS://example.test"));
    assert!(!is_https_base_url("http://localhost:9000"));
    assert!(!is_https_base_url("not-a-url"));
}

#[tokio::test]
async fn test_browser_origin_guard_fails_closed_and_api_policy_allows_headerless_clients() {
    let server_cfg = HttpServerConfig {
        base_url: "https://example.test".to_string(),
        ..Default::default()
    };
    let guarded = Router::new()
        .route(
            "/",
            post(|| async { StatusCode::NO_CONTENT })
                .put(|| async { StatusCode::NO_CONTENT })
                .delete(|| async { StatusCode::NO_CONTENT }),
        )
        .route_layer(middleware::from_fn_with_state(
            server_cfg.clone(),
            enforce_browser_same_origin,
        ));

    for method in [Method::POST, Method::PUT, Method::DELETE] {
        let response = guarded
            .clone()
            .oneshot(
                Request::builder()
                    .method(method)
                    .uri("/")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    let same_origin = guarded
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/")
                .header("Sec-Fetch-Site", "same-origin")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(same_origin.status(), StatusCode::NO_CONTENT);

    let api = Router::new()
        .route("/", post(|| async { StatusCode::NO_CONTENT }))
        .route_layer(middleware::from_fn_with_state(
            server_cfg,
            enforce_api_origin,
        ));
    let headerless = api
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(headerless.status(), StatusCode::NO_CONTENT);
    let cross_site = api
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/")
                .header("Sec-Fetch-Site", "cross-site")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cross_site.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn test_browser_origin_guard_rejects_conflicting_or_foreign_evidence() {
    let server_cfg = HttpServerConfig {
        base_url: "https://example.test".to_string(),
        ..Default::default()
    };
    let router = Router::new()
        .route("/", post(|| async { StatusCode::NO_CONTENT }))
        .route_layer(middleware::from_fn_with_state(
            server_cfg,
            enforce_browser_same_origin,
        ));

    for request in [
        Request::builder()
            .method(Method::POST)
            .uri("/")
            .header("Sec-Fetch-Site", "same-origin")
            .header("Sec-Fetch-Site", "cross-site")
            .body(Body::empty())
            .unwrap(),
        Request::builder()
            .method(Method::POST)
            .uri("/")
            .header(ORIGIN, "https://attacker.test")
            .body(Body::empty())
            .unwrap(),
    ] {
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn test_global_security_headers_and_host_scoped_hsts() {
    let router = TestRouterBuilder::new(MockDB::new(), MockNotificationsManager::new())
        .with_server_cfg(HttpServerConfig {
            base_url: "https://example.test".to_string(),
            redirect_hosts: Some(vec!["old.example.test".to_string()]),
            ..Default::default()
        })
        .without_same_origin_browser_header()
        .build()
        .await;

    for (request, expected_status, expect_hsts) in [
        (
            Request::builder().uri("/health-check").body(Body::empty()).unwrap(),
            StatusCode::OK,
            true,
        ),
        (
            Request::builder()
                .method(Method::POST)
                .uri("/jobs/mock-interviews/request")
                .body(Body::empty())
                .unwrap(),
            StatusCode::FORBIDDEN,
            true,
        ),
        (
            Request::builder()
                .uri("/health-check")
                .header(HOST, "old.example.test")
                .body(Body::empty())
                .unwrap(),
            StatusCode::PERMANENT_REDIRECT,
            false,
        ),
    ] {
        let response = router.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), expected_status);
        assert_eq!(
            response.headers().get("x-content-type-options").unwrap(),
            "nosniff"
        );
        assert_eq!(response.headers().get("x-frame-options").unwrap(), "DENY");
        assert_eq!(
            response.headers().get("referrer-policy").unwrap(),
            "strict-origin-when-cross-origin"
        );
        assert_eq!(
            response.headers().get("permissions-policy").unwrap(),
            "camera=(self), microphone=(), geolocation=(), payment=(), usb=()"
        );
        assert_eq!(
            response.headers().get("strict-transport-security").is_some(),
            expect_hsts
        );
    }
}

#[tokio::test]
async fn test_legacy_opportunities_brand_path_redirects_to_goup_brand() {
    let router = TestRouterBuilder::new(MockDB::new(), MockNotificationsManager::new())
        .build()
        .await;
    let response = router
        .oneshot(
            Request::builder()
                .uri("/opportunities/brand")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(
        response.headers().get(LOCATION).unwrap(),
        &HeaderValue::from_static("/goup/brand")
    );
}

#[tokio::test]
async fn test_current_commit_htmx_request_runs_handler() {
    // Setup router with commit SHA middleware
    let router = Router::new()
        .route("/", get(|| async { "fresh fragment" }))
        .layer(middleware::from_fn(refresh_stale_clients));

    // Send request with current commit SHA
    let request = Request::builder()
        .uri("/")
        .header("HX-Request", "true")
        .header(COMMIT_SHA_HEADER, COMMIT_SHA)
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::OK);
    assert_eq!(
        parts.headers.get(COMMIT_SHA_HEADER).unwrap(),
        &HeaderValue::from_static(COMMIT_SHA)
    );
    assert_eq!(String::from_utf8(bytes.to_vec()).unwrap(), "fresh fragment");
}

#[tokio::test]
async fn test_current_commit_ocg_fetch_request_runs_handler() {
    // Setup router with commit SHA middleware
    let router = Router::new()
        .route("/", get(|| async { "fresh json" }))
        .layer(middleware::from_fn(refresh_stale_clients));

    // Send request with current commit SHA
    let request = Request::builder()
        .uri("/")
        .header("X-OCG-Fetch", "true")
        .header(COMMIT_SHA_HEADER, COMMIT_SHA)
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::OK);
    assert_eq!(
        parts.headers.get(COMMIT_SHA_HEADER).unwrap(),
        &HeaderValue::from_static(COMMIT_SHA)
    );
    assert_eq!(String::from_utf8(bytes.to_vec()).unwrap(), "fresh json");
}

#[tokio::test]
async fn test_default_response_cache_header_is_private_no_store() {
    // Setup database mock
    let mut db = MockDB::new();
    db.expect_get_site_settings()
        .times(1)
        .returning(|| Ok(sample_site_settings()));

    // Setup notifications manager mock
    let nm = MockNotificationsManager::new();

    // Setup router and send request
    let router = TestRouterBuilder::new(db, nm).build().await;
    let request = Request::builder()
        .method("GET")
        .uri("/log-in")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();

    // Check response matches expectations
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(
        response.headers().get(CACHE_CONTROL).unwrap(),
        &HeaderValue::from_static(CACHE_CONTROL_PRIVATE_NO_STORE)
    );
    assert_eq!(
        response.headers().get(COMMIT_SHA_HEADER).unwrap(),
        &HeaderValue::from_static(COMMIT_SHA)
    );
}

#[tokio::test]
async fn test_favicon_route_returns_not_found_without_configured_url() {
    // Setup database mock
    let mut db = MockDB::new();
    db.expect_get_site_settings()
        .times(1)
        .returning(|| Ok(sample_site_settings()));

    // Setup notifications manager mock
    let nm = MockNotificationsManager::new();

    // Setup router and send request
    let router = TestRouterBuilder::new(db, nm).build().await;
    let request = Request::builder()
        .method("GET")
        .uri("/favicon.ico")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::NOT_FOUND);
    assert!(bytes.is_empty());
}

#[tokio::test]
async fn test_favicon_route_returns_redirect_with_cache_header() {
    // Setup database mock
    let favicon_url = "https://example.test/favicon.ico".to_string();
    let mut site_settings = sample_site_settings();
    site_settings.favicon_url = Some(favicon_url.clone());

    let mut db = MockDB::new();
    db.expect_get_site_settings()
        .times(1)
        .returning(move || Ok(site_settings.clone()));

    // Setup notifications manager mock
    let nm = MockNotificationsManager::new();

    // Setup router and send request
    let router = TestRouterBuilder::new(db, nm).build().await;
    let request = Request::builder()
        .method("GET")
        .uri("/favicon.ico")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::SEE_OTHER);
    assert_eq!(
        parts.headers.get(CACHE_CONTROL).unwrap(),
        &HeaderValue::from_static("no-cache")
    );
    assert_eq!(
        parts.headers.get(LOCATION).unwrap(),
        &HeaderValue::from_str(&favicon_url).unwrap()
    );
    assert!(bytes.is_empty());
}

#[tokio::test]
async fn test_favicon_route_surfaces_db_errors_as_internal_server_error() {
    // Setup database mock
    let mut db = MockDB::new();
    db.expect_get_site_settings()
        .times(1)
        .returning(|| Err(anyhow!("db error")));

    // Setup notifications manager mock
    let nm = MockNotificationsManager::new();

    // Setup router and send request
    let router = TestRouterBuilder::new(db, nm).build().await;
    let request = Request::builder()
        .method("GET")
        .uri("/favicon.ico")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();

    // Check response matches expectations
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
}

#[tokio::test]
async fn test_health_check_returns_ok() {
    // Run handler
    let response = health_check().await.into_response();
    let (parts, body) = response.into_parts();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::OK);
    assert!(to_bytes(body, usize::MAX).await.unwrap().is_empty());
}

#[tokio::test]
async fn test_livez_returns_ok_without_state() {
    let response = livez().await.into_response();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_agent_discovery_resources_are_machine_readable() {
    let db = MockDB::new();
    let nm = MockNotificationsManager::new();
    let router = TestRouterBuilder::new(db, nm)
        .with_server_cfg(HttpServerConfig {
            base_url: "https://goup.vc".to_string(),
            ..HttpServerConfig::default()
        })
        .build()
        .await;

    let robots = router
        .clone()
        .oneshot(Request::builder().uri("/robots.txt").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (parts, body) = robots.into_parts();
    assert_eq!(parts.status, StatusCode::OK);
    assert_eq!(
        parts.headers.get(CONTENT_TYPE).unwrap(),
        "text/plain; charset=utf-8"
    );
    let body = String::from_utf8(to_bytes(body, usize::MAX).await.unwrap().to_vec()).unwrap();
    assert!(body.contains("User-agent: GPTBot"));
    assert!(body.contains("Content-Signal: ai-train=no, search=yes, ai-input=no"));
    assert!(body.contains("Sitemap: https://goup.vc/sitemap.xml"));

    let sitemap = router
        .clone()
        .oneshot(Request::builder().uri("/sitemap.xml").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let (parts, body) = sitemap.into_parts();
    assert_eq!(parts.status, StatusCode::OK);
    assert_eq!(
        parts.headers.get(CONTENT_TYPE).unwrap(),
        "application/xml; charset=utf-8"
    );
    let body = String::from_utf8(to_bytes(body, usize::MAX).await.unwrap().to_vec()).unwrap();
    assert!(body.contains("<loc>https://goup.vc/docs</loc>"));

    let catalog = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/.well-known/api-catalog")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let (parts, body) = catalog.into_parts();
    assert_eq!(parts.status, StatusCode::OK);
    assert_eq!(
        parts.headers.get(CONTENT_TYPE).unwrap(),
        "application/linkset+json; charset=utf-8"
    );
    let body = String::from_utf8(to_bytes(body, usize::MAX).await.unwrap().to_vec()).unwrap();
    assert!(body.contains("https://goup.vc/openapi.yaml"));
    assert!(body.contains("https://goup.vc/api/v1/health"));

    let skills = router
        .oneshot(
            Request::builder()
                .uri("/.well-known/agent-skills/index.json")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(skills.status(), StatusCode::OK);
    assert_eq!(
        skills.headers().get(CONTENT_TYPE).unwrap(),
        "application/json; charset=utf-8"
    );
}

#[tokio::test]
async fn test_homepage_markdown_response_and_discovery_links() {
    let db = MockDB::new();
    let nm = MockNotificationsManager::new();
    let router = TestRouterBuilder::new(db, nm).build().await;

    let markdown = router
        .clone()
        .oneshot(
            Request::builder()
                .uri("/")
                .header("Accept", "text/markdown")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let (parts, body) = markdown.into_parts();
    assert_eq!(parts.status, StatusCode::OK);
    assert_eq!(
        parts.headers.get(CONTENT_TYPE).unwrap(),
        "text/markdown; charset=utf-8"
    );
    assert_eq!(parts.headers.get("vary").unwrap(), "Accept");
    let body = String::from_utf8(to_bytes(body, usize::MAX).await.unwrap().to_vec()).unwrap();
    assert!(body.starts_with("# GOUP Alliance"));

    let html_router = Router::new()
        .route("/", get(|| async { axum::response::Html("homepage") }))
        .layer(middleware::from_fn(add_agent_discovery_links));
    let html = html_router
        .oneshot(
            Request::builder()
                .uri("/")
                .header("Accept", "text/html")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(html.status(), StatusCode::OK);
    assert!(html.headers().get_all("link").iter().any(|value| {
        value
            .to_str()
            .is_ok_and(|value| value.contains("/.well-known/api-catalog"))
    }));
}

#[tokio::test]
async fn test_missing_route_returns_not_found_page() {
    // Setup database mock
    let mut db = MockDB::new();
    db.expect_get_site_settings()
        .times(1)
        .returning(|| Ok(sample_site_settings()));

    // Setup notifications manager mock
    let nm = MockNotificationsManager::new();

    // Setup router and send request
    let router = TestRouterBuilder::new(db, nm).build().await;
    let request = Request::builder()
        .method("GET")
        .uri("/missing/page")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::NOT_FOUND);
    assert_eq!(
        parts.headers.get(CONTENT_TYPE).unwrap(),
        &HeaderValue::from_static("text/html; charset=utf-8")
    );
    assert_eq!(
        parts.headers.get(CACHE_CONTROL).unwrap(),
        &HeaderValue::from_static(CACHE_CONTROL_PUBLIC_SHARED)
    );
    assert_eq!(parts.headers.get("X-OCG-Not-Found").unwrap(), "true");
    assert_eq!(parts.headers.get("HX-Retarget").unwrap(), "body");
    assert_eq!(parts.headers.get("HX-Reswap").unwrap(), "innerHTML");
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.contains("We could not find that page"));
    assert!(body.contains("Go to home page"));
}

#[tokio::test]
async fn test_payments_webhook_route_is_not_mounted_without_payments_config() {
    // Setup database mock
    let mut db = MockDB::new();
    db.expect_get_site_settings()
        .times(1)
        .returning(|| Ok(sample_site_settings()));

    // Setup notifications manager mock
    let nm = MockNotificationsManager::new();

    // Setup router and send request
    let router = TestRouterBuilder::new(db, nm).build().await;
    let request = Request::builder()
        .method("POST")
        .uri("/webhooks/payments")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::NOT_FOUND);
    assert_eq!(
        parts.headers.get(CONTENT_TYPE).unwrap(),
        &HeaderValue::from_static("text/html; charset=utf-8")
    );
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.contains("We could not find that page"));
}

#[tokio::test]
async fn test_redirect_old_hosts_redirects_matching_host() {
    // Setup router with redirect host configuration
    let server_cfg = HttpServerConfig {
        base_url: "https://example.com".to_string(),
        redirect_hosts: Some(vec!["old.example.com".to_string()]),
        ..Default::default()
    };
    let router: Router<()> = Router::new()
        .route("/", get(|| async { "ok" }))
        .layer(middleware::from_fn_with_state(
            server_cfg.clone(),
            redirect_old_hosts,
        ))
        .with_state(server_cfg);

    // Send request from old host
    let request = Request::builder()
        .uri("/some/path?query=value")
        .header(HOST, "old.example.com:8080")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();

    // Check response matches expectations
    assert_eq!(response.status(), StatusCode::PERMANENT_REDIRECT);
    assert_eq!(
        response.headers().get(LOCATION).unwrap(),
        &HeaderValue::from_static("https://example.com")
    );
}

#[test]
fn test_custom_domain_authenticated_routes_require_canonical_host() {
    let target = CustomDomainTarget {
        alliance_name: "goup".to_string(),
        event_slug: None,
        group_slug: "sf".to_string(),
        hostname: "sf.example.com".to_string(),
    };

    assert!(requires_canonical_host(
        &Method::POST,
        "/events/123/attend",
        &target
    ));
    assert!(requires_canonical_host(&Method::GET, "/log-in", &target));
    assert!(requires_canonical_host(
        &Method::GET,
        "/verify-email/code",
        &target
    ));
    assert!(requires_canonical_host(
        &Method::GET,
        "/goup/group/another-group",
        &target
    ));
    assert!(requires_canonical_host(
        &Method::GET,
        "/goup/group/sf/event/unrelated-event",
        &target
    ));
    assert!(!requires_canonical_host(
        &Method::GET,
        "/goup/group/sf",
        &target
    ));
    assert!(requires_canonical_host(
        &Method::GET,
        "/goup/group/group-id/membership",
        &target
    ));
    assert!(!requires_canonical_host(
        &Method::GET,
        "/static/app.js",
        &target
    ));
}

#[test]
fn test_request_hostname_normalizes_case_and_port() {
    let request = Request::builder()
        .uri("/")
        .header(HOST, "Events.Example.COM:443")
        .body(Body::empty())
        .unwrap();

    assert_eq!(
        request_hostname(&request).as_deref(),
        Some("events.example.com")
    );
}

#[tokio::test]
async fn test_active_custom_domain_redirects_login_to_canonical_host() {
    let mut db = MockDB::new();
    db.expect_resolve_active_custom_domain()
        .withf(|hostname| hostname == "auth-route.example.test")
        .times(1)
        .returning(|hostname| {
            Ok(Some(CustomDomainTarget {
                alliance_name: "goup".to_string(),
                event_slug: None,
                group_slug: "sf".to_string(),
                hostname: hostname.to_string(),
            }))
        });
    let router = TestRouterBuilder::new(db, MockNotificationsManager::new())
        .with_server_cfg(HttpServerConfig {
            base_url: "https://goup.vc".to_string(),
            ..Default::default()
        })
        .build()
        .await;

    let response = router
        .oneshot(
            Request::builder()
                .uri("/log-in?next_url=%2Fdashboard")
                .header(HOST, "auth-route.example.test")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::TEMPORARY_REDIRECT);
    assert_eq!(
        response.headers().get(LOCATION).unwrap(),
        "https://goup.vc/log-in?next_url=%2Fdashboard"
    );
}

#[tokio::test]
async fn test_unknown_custom_host_is_rejected() {
    let mut db = MockDB::new();
    db.expect_resolve_active_custom_domain()
        .withf(|hostname| hostname == "unknown-route.example.test")
        .times(1)
        .returning(|_| Ok(None));
    let router = TestRouterBuilder::new(db, MockNotificationsManager::new())
        .with_server_cfg(HttpServerConfig {
            base_url: "https://goup.vc".to_string(),
            ..Default::default()
        })
        .build()
        .await;

    let response = router
        .oneshot(
            Request::builder()
                .uri("/")
                .header(HOST, "unknown-route.example.test")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::MISDIRECTED_REQUEST);
}

#[tokio::test]
async fn test_stale_hx_request_refreshes_without_running_handler() {
    // Setup router with commit SHA middleware
    let router = Router::new()
        .route("/", get(|| async { "stale fragment" }))
        .layer(middleware::from_fn(refresh_stale_clients));

    // Send stale HTMX request
    let request = Request::builder()
        .uri("/")
        .header("HX-Request", "true")
        .header(COMMIT_SHA_HEADER, "older-commit")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::NO_CONTENT);
    assert_eq!(
        parts.headers.get(CACHE_CONTROL).unwrap(),
        &HeaderValue::from_static(CACHE_CONTROL_NO_STORE)
    );
    assert_eq!(parts.headers.get("HX-Refresh").unwrap(), "true");
    assert_eq!(
        parts.headers.get(COMMIT_SHA_HEADER).unwrap(),
        &HeaderValue::from_static(COMMIT_SHA)
    );
    assert!(to_bytes(body, usize::MAX).await.unwrap().is_empty());
}

#[tokio::test]
async fn test_stale_ocg_fetch_request_refreshes_without_running_handler() {
    // Setup router with commit SHA middleware
    let router = Router::new()
        .route("/", get(|| async { "stale json" }))
        .layer(middleware::from_fn(refresh_stale_clients));

    // Send stale OCG fetch request
    let request = Request::builder()
        .uri("/")
        .header("X-OCG-Fetch", "true")
        .header(COMMIT_SHA_HEADER, "older-commit")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::NO_CONTENT);
    assert_eq!(parts.headers.get("X-OCG-Refresh").unwrap(), "true");
    assert!(parts.headers.get("HX-Refresh").is_none());
    assert!(to_bytes(body, usize::MAX).await.unwrap().is_empty());
}

#[tokio::test]
async fn test_static_handler_missing_asset_returns_not_found() {
    // Run handler
    let uri = Uri::from_static("/static/does/not/exist.txt");
    let response = static_handler(uri).await.into_response();
    let (parts, body) = response.into_parts();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::NOT_FOUND);
    assert!(to_bytes(body, usize::MAX).await.unwrap().is_empty());
}

#[tokio::test]
async fn test_static_handler_serves_existing_asset() {
    // Run handler
    let uri = Uri::from_static("/static/images/icons/arrow_left.svg");
    let response = static_handler(uri).await.into_response();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::OK);
    assert_eq!(
        parts.headers.get(CONTENT_TYPE).unwrap(),
        &HeaderValue::from_static("image/svg+xml")
    );
    assert_eq!(
        parts.headers.get(CACHE_CONTROL).unwrap(),
        &HeaderValue::from_static(CACHE_CONTROL_STATIC_IMAGES)
    );
    assert!(!bytes.is_empty());
}

#[tokio::test]
async fn test_static_handler_serves_hashed_css_asset_with_immutable_cache() {
    // Run handler
    let path = static_path_with_prefix_and_suffix("css/", ".css");
    let uri = Uri::try_from(format!("/static/{path}")).unwrap();
    let response = static_handler(uri).await.into_response();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::OK);
    assert_eq!(
        parts.headers.get(CONTENT_TYPE).unwrap(),
        &HeaderValue::from_static("text/css")
    );
    assert_eq!(
        parts.headers.get(CACHE_CONTROL).unwrap(),
        &HeaderValue::from_static(CACHE_CONTROL_IMMUTABLE)
    );
    assert!(!bytes.is_empty());
}

#[tokio::test]
async fn test_static_handler_serves_hashed_js_asset_with_immutable_cache() {
    // Run handler
    let path = static_path_with_prefix_and_suffix("js/", ".js");
    let uri = Uri::try_from(format!("/static/{path}")).unwrap();
    let response = static_handler(uri).await.into_response();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::OK);
    assert_eq!(
        parts.headers.get(CONTENT_TYPE).unwrap(),
        &HeaderValue::from_static("text/javascript")
    );
    assert_eq!(
        parts.headers.get(CACHE_CONTROL).unwrap(),
        &HeaderValue::from_static(CACHE_CONTROL_IMMUTABLE)
    );
    assert!(!bytes.is_empty());
}

#[tokio::test]
async fn test_static_handler_serves_vendor_asset_with_immutable_cache() {
    // Run handler
    let uri = Uri::from_static("/static/vendor/js/htmx.v2.0.7.min.js");
    let response = static_handler(uri).await.into_response();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::OK);
    assert_eq!(
        parts.headers.get(CONTENT_TYPE).unwrap(),
        &HeaderValue::from_static("text/javascript")
    );
    assert_eq!(
        parts.headers.get(CACHE_CONTROL).unwrap(),
        &HeaderValue::from_static(CACHE_CONTROL_IMMUTABLE)
    );
    assert!(!bytes.is_empty());
}

#[tokio::test]
async fn test_zoom_webhook_route_is_not_mounted_when_zoom_is_disabled() {
    // Setup database mock
    let mut db = MockDB::new();
    db.expect_get_site_settings()
        .times(1)
        .returning(|| Ok(sample_site_settings()));

    // Setup disabled Zoom configuration
    let mut meetings_cfg = sample_zoom_meetings_cfg("zoom-secret");
    if let Some(zoom_cfg) = meetings_cfg.zoom.as_mut() {
        zoom_cfg.enabled = false;
    }

    // Setup notifications manager mock
    let nm = MockNotificationsManager::new();

    // Setup router and send request
    let router = TestRouterBuilder::new(db, nm)
        .with_meetings_cfg(meetings_cfg)
        .build()
        .await;
    let request = Request::builder()
        .method("POST")
        .uri("/webhooks/zoom")
        .body(Body::empty())
        .unwrap();
    let response = router.oneshot(request).await.unwrap();
    let (parts, body) = response.into_parts();
    let bytes = to_bytes(body, usize::MAX).await.unwrap();

    // Check response matches expectations
    assert_eq!(parts.status, StatusCode::NOT_FOUND);
    assert_eq!(
        parts.headers.get(CONTENT_TYPE).unwrap(),
        &HeaderValue::from_static("text/html; charset=utf-8")
    );
    let body = String::from_utf8(bytes.to_vec()).unwrap();
    assert!(body.contains("We could not find that page"));
}

// Helpers.

/// Finds an embedded static asset path matching the given prefix and suffix.
fn static_path_with_prefix_and_suffix(prefix: &str, suffix: &str) -> String {
    StaticFile::iter()
        .find(|path| path.starts_with(prefix) && path.ends_with(suffix))
        .unwrap_or_else(|| panic!("{prefix} asset ending with {suffix} to exist"))
        .to_string()
}
