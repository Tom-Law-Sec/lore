//! Loopback HTTP and optional private Unix socket (0600).
//! Terminate HTTPS at a trusted proxy. API sessions are checked on both transports.
//! When a built web dist exists (`LORE_WEB_DIST`, default `./lore-web/dist`),
//! it is served statically at `/` so a single `lore-api` process is a full
//! server reachable from other PCs (API routes keep priority).

mod access;
mod accounts;
mod ai_providers;
mod call;
mod cloud_storage;
mod course_gen;
mod db;
mod evidence;
mod illustrations;
mod integrations;
mod jobs;
mod kana;
mod materials;
mod newpipe;
mod pedagogy;
mod progress;
mod routes;
mod sandbox;
mod secret_file;
mod speech;
mod study;
mod study_pdf;
mod teaching;
mod team;
mod word_art;

use std::net::SocketAddr;
use std::path::PathBuf;

const DEFAULT_BIND: &str = "127.0.0.1:8880";
const DEFAULT_DB: &str = "sqlite://lore.db";

pub fn validate_bind_addr(raw: &str) -> Result<SocketAddr, String> {
    let addr: SocketAddr = raw.parse().map_err(|_| "Invalid bind address")?;
    if !addr.ip().is_loopback() {
        return Err("Use loopback behind an HTTPS proxy".into());
    }
    Ok(addr)
}
pub fn resolve_bind_addr(args: &[String]) -> Result<SocketAddr, String> {
    match args {
        [] => validate_bind_addr(DEFAULT_BIND),
        [addr] => validate_bind_addr(addr),
        [flag, addr] if flag == "--bind" => validate_bind_addr(addr),
        _ => Err("Expected a loopback address".into()),
    }
}

/// Built web dist to serve at `/`: `LORE_WEB_DIST` when set, else `./lore-web/dist`
/// if it exists. `None` when no dist is available (API-only mode).
pub fn web_dist_dir() -> Option<PathBuf> {
    if let Ok(raw) = std::env::var("LORE_WEB_DIST") {
        let path = PathBuf::from(raw.trim());
        if path.is_dir() {
            return Some(path);
        }
        eprintln!(
            "LORE_WEB_DIST {:?} is not a directory — serving API only",
            path.display()
        );
        return None;
    }
    let default = PathBuf::from("lore-web/dist");
    default.is_dir().then_some(default)
}

/// Static files. Trunk hashes the bundle names, so those never change under one URL.
fn web_router(dist: &std::path::Path) -> axum::Router {
    use tower_http::services::{ServeDir, ServeFile};
    axum::Router::new()
        .fallback_service(ServeDir::new(dist).fallback(ServeFile::new(dist.join("index.html"))))
        .layer(axum::middleware::from_fn(static_headers))
}

async fn static_headers(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    use axum::http::{HeaderValue, StatusCode, header};
    use axum::response::IntoResponse;
    let file = req.uri().path().rsplit('/').next().unwrap_or("").to_owned();
    let mut response = next.run(req).await;
    let html = response
        .headers()
        .get(header::CONTENT_TYPE)
        .is_some_and(|v| v.as_bytes().starts_with(b"text/html"));
    // An old tab asks for a bundle that an update removed. Answering with the
    // app page would let the service worker store HTML under a script URL.
    // Lesson ids hold dots too, as in /lesson/1.1, so match asset types by name.
    let asset = file.rsplit_once('.').is_some_and(|(_, kind)| {
        ["js", "wasm", "css", "json", "woff2", "png", "wav"].contains(&kind)
    });
    if html && asset {
        return StatusCode::NOT_FOUND.into_response();
    }
    let hashed = file
        .split(['-', '_', '.'])
        .any(|part| (15..=16).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_hexdigit()));
    response.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static(if hashed {
            "public, max-age=31536000, immutable"
        } else {
            "no-cache"
        }),
    );
    response
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate()).expect("listen for SIGTERM");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = term.recv() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
    println!("lore-api shutting down...");
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let addr = resolve_bind_addr(&args).unwrap_or_else(|msg| panic!("{msg}"));

    let db_url = std::env::var("LORE_DATABASE_URL").unwrap_or_else(|_| DEFAULT_DB.to_string());
    let pool = db::init_db(&db_url).await.expect("init sqlite db");

    // Resume any unfinished background course unit builds across restarts.
    let resume_pool = pool.clone();
    tokio::spawn(async move {
        course_gen::resume_pending_units(resume_pool).await;
    });

    let app = access::protect(routes::build_router(pool), addr);

    // Serve the built Leptos PWA statically at `/` (SPA fallback to index.html)
    // when a dist exists; API routes registered above keep priority.
    let app = match web_dist_dir() {
        Some(dist) => {
            println!("serving web dist {} at /", dist.display());
            app.fallback_service(web_router(&dist))
        }
        None => app,
    };
    // Outermost, so the page itself is covered and not only the API replies.
    let app = access::harden(app);

    let tcp_listener = tokio::net::TcpListener::bind(addr).await.expect("bind tcp");
    println!("lore-api listening on http://{addr}");

    #[cfg(unix)]
    let unix_sock = std::env::var("LORE_UNIX_SOCKET")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from);

    #[cfg(unix)]
    if let Some(sock_path) = unix_sock {
        if let Some(parent) = sock_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(meta) = std::fs::symlink_metadata(&sock_path) {
            use std::os::unix::fs::FileTypeExt;
            assert!(
                meta.file_type().is_socket(),
                "Refusing to replace non-socket"
            );
            std::fs::remove_file(&sock_path).expect("Remove old socket");
        }
        let uds_listener = tokio::net::UnixListener::bind(&sock_path).expect("bind unix socket");
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&sock_path, std::fs::Permissions::from_mode(0o600))
                .expect("restrict unix socket to its owner");
        }
        println!("lore-api listening on unix://{}", sock_path.display());

        let app_tcp = app.clone();
        let sock_cleanup = sock_path.clone();
        tokio::select! {
            res = axum::serve(tcp_listener, app_tcp) => {
                if let Err(e) = res { eprintln!("tcp server error: {e}"); }
            }
            res = axum::serve(uds_listener, app) => {
                if let Err(e) = res { eprintln!("unix socket server error: {e}"); }
            }
            _ = shutdown_signal() => {}
        }
        let _ = std::fs::remove_file(&sock_cleanup);
        return;
    }

    tokio::select! {
        res = axum::serve(tcp_listener, app) => res.expect("serve"),
        _ = shutdown_signal() => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lore_core::GameState;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    #[test]
    fn rejects_unspecified_bind_address() {
        assert!(validate_bind_addr("0.0.0.0:8880").is_err());
        assert!(validate_bind_addr("[::]:8880").is_err());
        assert!(validate_bind_addr("127.0.0.1:8880").is_ok());
        assert!(validate_bind_addr("192.0.2.10:8880").is_err());
    }
    #[test]
    fn loopback_only() {
        assert!(resolve_bind_addr(&["--lan".into()]).is_err());
        assert!(resolve_bind_addr(&["--bind".into(), "127.0.0.1:9000".into()]).is_ok());
    }

    async fn send_http(addr: SocketAddr, method: &str, path: &str, body: Option<&str>) -> String {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let req = match body {
            Some(b) => format!(
                "{method} {path} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{b}",
                b.len()
            ),
            None => {
                format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            }
        };
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut buf = String::new();
        stream.read_to_string(&mut buf).await.unwrap();
        buf
    }

    #[tokio::test]
    async fn pages_get_security_headers_and_missing_bundles_are_404() {
        let dist = std::env::temp_dir().join(format!("lore-dist-{}", std::process::id()));
        std::fs::create_dir_all(&dist).unwrap();
        std::fs::write(dist.join("index.html"), "<!doctype html>".repeat(40)).unwrap();
        std::fs::write(dist.join("app-0123456789abcdef.js"), "let a=1;".repeat(200)).unwrap();
        let app = access::harden(axum::Router::new().fallback_service(web_router(&dist)));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move { axum::serve(listener, app).await.ok() });

        let page = send_http(addr, "GET", "/lesson/1.1", None)
            .await
            .to_lowercase();
        assert!(page.starts_with("http/1.1 200"), "{page}");
        assert!(page.contains("frame-ancestors 'none'") && page.contains("connect-src 'self'"));
        assert!(page.contains("x-frame-options: deny") && page.contains("cache-control: no-cache"));
        let bundle = send_http(addr, "GET", "/app-0123456789abcdef.js", None).await;
        assert!(bundle.contains("immutable"), "{bundle}");
        let stale = send_http(addr, "GET", "/app-fedcba9876543210.js", None).await;
        assert!(stale.starts_with("HTTP/1.1 404"), "{stale}");
        server.abort();
        std::fs::remove_dir_all(dist).unwrap();
    }

    #[tokio::test]
    async fn api_endpoints_work_against_sqlite_memory() {
        let pool = db::init_db("sqlite::memory:").await.expect("memory db");
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("ephemeral bind");
        let addr = listener.local_addr().unwrap();
        let app = routes::build_router(pool);

        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.ok();
        });

        let health = send_http(addr, "GET", "/health", None).await;
        assert!(health.starts_with("HTTP/1.1 200"));
        assert!(health.contains("lore-api"));

        let openapi = send_http(addr, "GET", "/api/openapi.json", None).await;
        assert!(openapi.starts_with("HTTP/1.1 200"));
        assert!(openapi.contains("\"Lore API\""));

        // Fresh database starts with zero hardcoded courses (real courses are generated & saved).
        let courses = send_http(addr, "GET", "/api/courses", None).await;
        assert!(courses.starts_with("HTTP/1.1 200"));
        assert!(courses.contains("[]"));

        let gs = GameState {
            xp: 90,
            ..Default::default()
        };
        let put_body = serde_json::to_string(&gs).unwrap();
        let put_resp = send_http(addr, "PUT", "/api/state", Some(&put_body)).await;
        assert!(put_resp.starts_with("HTTP/1.1 200"));
        let get_resp = send_http(addr, "GET", "/api/state", None).await;
        assert!(get_resp.contains("\"xp\":90"));

        let review = send_http(
            addr,
            "POST",
            "/api/srs/review",
            Some(r#"{"card_id":"fc-1","rating":"good"}"#),
        )
        .await;
        assert!(review.starts_with("HTTP/1.1 200"));
        assert!(review.contains("\"reps\":1"));

        let kit = send_http(addr, "GET", "/api/kit/wireshark", None).await;
        assert!(kit.starts_with("HTTP/1.1 200"));
        assert!(kit.contains("Wireshark"));

        let q = send_http(addr, "GET", "/api/admin/quarantine", None).await;
        assert!(q.starts_with("HTTP/1.1 200"));
        assert!(q.contains("[]"));

        server.abort();
    }
}
