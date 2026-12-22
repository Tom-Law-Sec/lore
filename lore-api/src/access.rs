//! Single-learner access. The long-lived pairing key never goes into a URL or browser storage.
use axum::{
    Json, Router,
    extract::{Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::post,
};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use tower_http::cors::CorsLayer;

struct Access {
    key: String,
    origins: Vec<HeaderValue>,
    sessions: Mutex<VecDeque<(String, Instant)>>,
}
fn matches_key(a: &str, b: &str) -> bool {
    a.as_bytes().ct_eq(b.as_bytes()).into()
}
fn bearer(req: &Request) -> &str {
    req.headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .unwrap_or("")
}
async fn pair(State(state): State<Arc<Access>>, req: Request) -> Response {
    if !matches_key(&state.key, bearer(&req)) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let mut bytes = [0u8; 32];
    if getrandom::fill(&mut bytes).is_err() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
    use std::fmt::Write;
    let mut token = String::with_capacity(64);
    for b in bytes {
        write!(token, "{b:02x}").unwrap();
    }
    let mut sessions = state.sessions.lock().unwrap();
    if sessions.len() >= 32 {
        sessions.pop_front();
    }
    sessions.push_back((token.clone(), Instant::now()));
    Json(serde_json::json!({"session":token})).into_response()
}
async fn guard(State(state): State<Arc<Access>>, req: Request, next: Next) -> Response {
    let path = req.uri().path();
    if req
        .headers()
        .get(header::ORIGIN)
        .is_some_and(|o| !state.origins.contains(o))
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let api = path != "/health";
    if api && path != "/api/session" {
        let presented = bearer(&req);
        let allowed = {
            let mut sessions = state.sessions.lock().unwrap();
            sessions.retain(|(_, t)| t.elapsed() < Duration::from_secs(86400));
            let valid = sessions.iter().any(|(s, _)| matches_key(s, presented));
            if valid && path == "/api/logout" {
                sessions.retain(|(s, _)| s != presented);
            }
            valid
        };
        if !allowed {
            return StatusCode::UNAUTHORIZED.into_response();
        }
    }
    let mut response = next.run(req).await;
    if api {
        response
            .headers_mut()
            .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
    response
}

// Trunk inlines its loader and our scripts, so scripts need 'unsafe-inline'.
// connect-src keeps an injected script from sending the session elsewhere.
// frame-src stays open to HTTPS for a learner's own Piped instance.
const CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; \
style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' data: blob:; \
font-src 'self' data:; connect-src 'self'; worker-src 'self' blob:; frame-src https:; \
frame-ancestors 'none'; object-src 'none'; base-uri 'none'; form-action 'self'";

async fn security_headers(req: Request, next: Next) -> Response {
    let mut response = next.run(req).await;
    let h = response.headers_mut();
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    h.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(CSP),
    );
    response
}

/// Headers and compression for every reply, static files included.
pub fn harden(app: Router) -> Router {
    use tower_http::compression::{
        CompressionLayer,
        predicate::{DefaultPredicate, NotForContentType, Predicate},
    };
    let compressible = DefaultPredicate::new()
        .and(NotForContentType::const_new("video/"))
        .and(NotForContentType::const_new("audio/"))
        .and(NotForContentType::const_new("font/"));
    app.layer(CompressionLayer::new().compress_when(compressible))
        .layer(middleware::from_fn(security_headers))
}
pub fn protect(app: Router, addr: std::net::SocketAddr) -> Router {
    assert!(
        addr.ip().is_loopback(),
        "Use loopback behind an HTTPS reverse proxy"
    );
    let path = std::env::var_os("LORE_KEY_FILE").expect("Set LORE_KEY_FILE using install.sh");
    let file = std::fs::File::open(path).expect("Open Lore access key");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            file.metadata().unwrap().permissions().mode() & 0o077,
            0,
            "Restrict the key to its owner"
        );
    }
    let key = std::io::read_to_string(file)
        .expect("Read Lore access key")
        .trim()
        .to_owned();
    assert!(
        key.len() == 64 && key.bytes().all(|b| b.is_ascii_hexdigit()),
        "Expected a 32-byte random key in hex"
    );
    let mut origins = vec![
        format!("http://{addr}").parse().unwrap(),
        format!("http://localhost:{}", addr.port()).parse().unwrap(),
        HeaderValue::from_static("https://tauri.localhost"),
        HeaderValue::from_static("http://tauri.localhost"),
        HeaderValue::from_static("tauri://localhost"),
    ];
    if let Ok(url) = std::env::var("LORE_ORIGIN") {
        let u = reqwest::Url::parse(&url).expect("Invalid public origin");
        assert!(
            u.scheme() == "https" && u.origin().ascii_serialization() == url,
            "Expected HTTPS origin without path"
        );
        origins.push(url.parse().unwrap());
    }
    let cors = CorsLayer::new()
        .allow_origin(origins.clone())
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::RANGE,
            header::ACCEPT,
        ])
        .allow_methods([
            axum::http::Method::GET,
            axum::http::Method::POST,
            axum::http::Method::PUT,
            axum::http::Method::DELETE,
            axum::http::Method::PATCH,
            axum::http::Method::HEAD,
        ])
        .expose_headers([header::CONTENT_RANGE, header::ACCEPT_RANGES]);
    let state = Arc::new(Access {
        key,
        origins,
        sessions: Mutex::default(),
    });
    app.route("/api/session", post(pair).with_state(state.clone()))
        .route("/api/logout", post(|| async { StatusCode::NO_CONTENT }))
        .layer(middleware::from_fn_with_state(state, guard))
        .layer(cors)
}
