//! Single-learner access. The long-lived pairing key never goes into a URL or browser storage.
use crate::secret_file::{self, Secrets};
use axum::{
    Json, Router,
    extract::{Request, State},
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::post,
};
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{SystemTime, UNIX_EPOCH},
};
use subtle::ConstantTimeEq;
use tower_http::cors::CorsLayer;

struct Access {
    key: String,
    origins: Vec<HeaderValue>,
    sessions: Sessions,
}

/// Signed-in devices, kept across restarts so the key is typed once per device.
/// Only token hashes are stored, in an owner-only file beside the key.
struct Sessions {
    path: PathBuf,
    map: Mutex<Secrets>,
    /// A change that has not reached disk yet, retried on the next request.
    unsaved: AtomicBool,
}
/// A device stays signed in this long after it was last used.
const SESSION_SECS: u64 = 90 * 86_400;
const MAX_DEVICES: usize = 32;
/// Entry holding the key's hash, so that rotating the key signs every device out.
const KEY_ENTRY: &str = "key";

fn hash(value: &str) -> String {
    hex::encode(Sha256::digest(value))
}
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
fn expiry(value: &str) -> u64 {
    value.parse().unwrap_or(0)
}

impl Sessions {
    fn load(path: PathBuf, key: &str) -> Self {
        let mut map = secret_file::load(&path).unwrap_or_else(|e| {
            eprintln!("sessions: {e}");
            Secrets::new()
        });
        if map.get(KEY_ENTRY) != Some(&hash(key)) {
            map = Secrets::from([(KEY_ENTRY.into(), hash(key))]);
        }
        Self {
            path,
            map: Mutex::new(map),
            unsaved: AtomicBool::new(false),
        }
    }

    /// False when the change did not reach disk and would not survive a restart.
    fn save(&self, map: &Secrets) -> bool {
        let saved = secret_file::save(&self.path, map)
            .inspect_err(|e| eprintln!("sessions: {e}"))
            .is_ok();
        self.unsaved.store(!saved, Ordering::Relaxed);
        saved
    }

    /// Only acknowledge a pairing once it will survive a restart. In particular
    /// a failed attempt at the device limit must not evict an existing device.
    fn add(&self, token: &str, now: u64) -> bool {
        let mut map = self.map.lock().unwrap();
        let previous = map.clone();
        map.retain(|k, v| k == KEY_ENTRY || expiry(v) > now);
        while map.len() > MAX_DEVICES {
            let oldest = map
                .iter()
                .filter(|(k, _)| *k != KEY_ENTRY)
                .min_by_key(|(_, v)| expiry(v))
                .map(|(k, _)| k.clone());
            let Some(oldest) = oldest else { break };
            map.remove(&oldest);
        }
        map.insert(hash(token), (now + SESSION_SECS).to_string());
        if self.save(&map) {
            return true;
        }
        *map = previous;
        false
    }

    /// Whether the token is signed in. Use pushes its expiry back, saved weekly.
    fn check(&self, token: &str, now: u64) -> bool {
        let mut map = self.map.lock().unwrap();
        if self.unsaved.load(Ordering::Relaxed) {
            self.save(&map);
        }
        let id = hash(token);
        let Some(until) = map.get(&id).map(|v| expiry(v)).filter(|t| *t > now) else {
            return false;
        };
        if until < now + SESSION_SECS - 7 * 86_400 {
            map.insert(id, (now + SESSION_SECS).to_string());
            self.save(&map);
        }
        true
    }

    fn remove(&self, token: &str) -> bool {
        let mut map = self.map.lock().unwrap();
        // Signed out at once, even when the disk refuses. False until it is written.
        map.remove(&hash(token));
        self.save(&map)
    }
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
    if !state.sessions.add(&token, now()) {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }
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
        if !state.sessions.check(presented, now()) {
            return StatusCode::UNAUTHORIZED.into_response();
        }
    }
    next.run(req).await
}

// Only the POST handler revokes the token. Method mismatches must not sign out a device.
async fn logout(State(state): State<Arc<Access>>, req: Request) -> StatusCode {
    if state.sessions.remove(bearer(&req)) {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::INTERNAL_SERVER_ERROR
    }
}

// Trunk inlines its loader and our scripts, so scripts need 'unsafe-inline'.
// connect-src keeps an injected script from sending the session elsewhere.
// frame-src stays open to HTTPS for a learner's own Piped instance.
const CSP: &str = "default-src 'self'; script-src 'self' 'unsafe-inline' 'wasm-unsafe-eval'; \
style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; media-src 'self' data: blob:; \
font-src 'self' data:; connect-src 'self'; worker-src 'self' blob:; frame-src https:; \
frame-ancestors 'none'; object-src 'none'; base-uri 'none'; form-action 'self'";

async fn security_headers(req: Request, next: Next) -> Response {
    let api = req.uri().path().starts_with("/api/");
    let mut response = next.run(req).await;
    let h = response.headers_mut();
    if api {
        h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    }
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
    let store = Path::new(&path).with_file_name("sessions.json");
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
    let sessions = Sessions::load(store, &key);
    let state = Arc::new(Access {
        key,
        origins,
        sessions,
    });
    app.route("/api/session", post(pair).with_state(state.clone()))
        .route("/api/logout", post(logout).with_state(state.clone()))
        .layer(middleware::from_fn_with_state(state, guard))
        .layer(cors)
}

#[test]
fn devices_stay_signed_in_until_logout_expiry_or_a_new_key() {
    let path = std::env::temp_dir().join(format!("lore-sessions-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let t = 1_800_000_000;
    Sessions::load(path.clone(), "k1").add("phone", t);
    let restarted = Sessions::load(path.clone(), "k1");
    assert!(restarted.check("phone", t + 80 * 86_400));
    assert!(restarted.check("phone", t + 160 * 86_400), "use renews it");
    assert!(!restarted.check("phone", t + 300 * 86_400), "idle expires");
    assert!(!std::fs::read_to_string(&path).unwrap().contains("phone"));
    restarted.remove("phone");
    assert!(!restarted.check("phone", t));
    restarted.add("phone", t);
    // A folder where the file belongs makes every save fail.
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(!restarted.add("new-phone", t));
    assert!(!restarted.check("new-phone", t));
    assert!(restarted.check("phone", t));
    assert!(!restarted.remove("phone"));
    assert!(!restarted.check("phone", t), "revoked even though unsaved");
    assert!(!restarted.remove("phone"), "a retry must not claim success");
    std::fs::remove_dir(&path).unwrap();
    assert!(!restarted.check("phone", t), "this request writes it");
    assert!(!Sessions::load(path.clone(), "k1").check("phone", t));
    restarted.add("phone", t);
    assert!(!Sessions::load(path.clone(), "k2").check("phone", t));
    std::fs::remove_file(path).unwrap();
}
