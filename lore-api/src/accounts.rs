//! Single-profile sign-in. Only official CLIs handle persistent credentials.
use crate::team::binary;
use axum::{
    Json,
    extract::Path,
    http::{HeaderMap, StatusCode as Error, header},
    response::IntoResponse,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    fs,
    path::{Path as Dir, PathBuf},
    process::Stdio,
    sync::LazyLock,
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::{Mutex, mpsc},
    time::timeout,
};

fn base() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default())
}
fn store() -> PathBuf {
    base().join(".local/share/lore/accounts")
}
pub fn home(id: &str) -> PathBuf {
    let path = store().join(id);
    if path.exists() { path } else { base() }
}
fn command(id: &str, dir: &Dir) -> Option<Command> {
    let mut c = Command::new(binary(id)?);
    c.env_clear()
        .env("HOME", dir)
        .env("LANG", "C.UTF-8")
        .env("PATH", crate::team::cli_path())
        .current_dir(std::env::temp_dir())
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Some(c)
}
async fn connected(id: &str, dir: &Dir) -> bool {
    let Some(mut c) = command(id, dir) else {
        return false;
    };
    c.args(["login", if id == "agy" { "--status" } else { "status" }]);
    let Ok(Ok(out)) = timeout(Duration::from_secs(8), c.output()).await else {
        return false;
    };
    out.status.success()
        && (id == "agy"
            || [&out.stdout, &out.stderr]
                .iter()
                .any(|b| String::from_utf8_lossy(b).contains("Logged in using ChatGPT")))
}

struct Session {
    key: String,
    state: Value,
    input: mpsc::Sender<String>,
}
static SESSIONS: LazyLock<Mutex<HashMap<String, Session>>> = LazyLock::new(Default::default);
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    action: String,
    #[serde(default)]
    session: String,
    #[serde(default)]
    code: String,
}

pub fn allowed(h: &HeaderMap) -> bool {
    let Some(origin) = h.get(header::ORIGIN) else {
        return true;
    };
    let Ok(s) = origin.to_str() else { return false };
    if std::env::var("LORE_ORIGIN").is_ok_and(|v| v == s) {
        return true;
    }
    matches!(
        s,
        "https://tauri.localhost" | "http://tauri.localhost" | "tauri://localhost"
    ) || h
        .get(header::HOST)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|host| {
            s == format!("https://{host}")
                || (s == format!("http://{host}")
                    && matches!(host.split(':').next(), Some("localhost" | "127.0.0.1")))
        })
}
pub async fn handle(
    Path(id): Path<String>,
    h: HeaderMap,
    Json(a): Json<Action>,
) -> Result<impl IntoResponse, Error> {
    if !allowed(&h) || !matches!(id.as_str(), "codex" | "agy") {
        return Err(Error::FORBIDDEN);
    }
    let dir = home(&id);
    let installed = binary(&id).is_some();
    let enabled = store().join("enabled").is_file() && installed;
    let value = if a.action == "status" {
        json!({"connected":connected(&id,&dir).await,"dedicated":dir!=base(),"enabled":enabled,"installed":installed})
    } else {
        if !enabled {
            return Err(Error::FORBIDDEN);
        }
        let mut sessions = SESSIONS.lock().await;
        if a.action == "disconnect" {
            if sessions.get(&id).is_some_and(|s| !s.input.is_closed()) || dir == base() {
                return Err(Error::CONFLICT);
            }
            sessions.remove(&id);
            // Keep an empty dedicated home so requests cannot revert to a host account.
            let mut c = command(&id, &dir).ok_or(Error::SERVICE_UNAVAILABLE)?;
            let done = timeout(Duration::from_secs(10), c.arg("logout").output()).await;
            if !matches!(done,Ok(Ok(ref o)) if o.status.success()) || connected(&id, &dir).await {
                return Err(Error::BAD_GATEWAY);
            }
            json!({"phase":"disconnected"})
        } else {
            if a.session.len() != 32 || !a.session.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Error::BAD_REQUEST);
            }
            if a.action == "start" {
                if sessions.get(&id).is_some_and(|s| !s.input.is_closed()) {
                    return Err(Error::CONFLICT);
                }
                let (tx, rx) = mpsc::channel(2);
                let state = json!({"phase":"starting"});
                sessions.insert(
                    id.clone(),
                    Session {
                        key: a.session.clone(),
                        input: tx,
                        state: state.clone(),
                    },
                );
                tokio::spawn(worker(id, a.session, rx));
                state
            } else {
                let s = sessions
                    .get_mut(&id)
                    .filter(|s| s.key == a.session)
                    .ok_or(Error::NOT_FOUND)?;
                match a.action.as_str() {
                    "poll" => s.state.clone(),
                    "cancel" => {
                        sessions.remove(&id);
                        json!({"phase":"cancelled"})
                    }
                    "finish"
                        if id == "agy"
                            && s.state["phase"] == "waiting"
                            && (8..=2048).contains(&a.code.len())
                            && a.code.bytes().all(|b| b.is_ascii_graphic()) =>
                    {
                        s.input.try_send(a.code).map_err(|_| Error::CONFLICT)?;
                        s.state = json!({"phase":"checking"});
                        s.state.clone()
                    }
                    _ => return Err(Error::BAD_REQUEST),
                }
            }
        }
    };
    Ok(([(header::CACHE_CONTROL, "no-store")], Json(value)))
}

fn challenge(id: &str, raw: &str) -> Option<Value> {
    // Strip CLI colour sequences. Never forward diagnostics or arbitrary links.
    let mut chars = raw.chars();
    let mut text = String::new();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.next() == Some('[') {
                chars.find(|x| x.is_ascii_alphabetic());
            }
        } else {
            text.push(c)
        }
    }
    if id == "agy" {
        let (lines, _) = text.rsplit_once('\n')?;
        let url = lines
            .split_whitespace()
            .find(|w| w.starts_with("https://accounts.google.com/"))?;
        let parsed = reqwest::Url::parse(url).ok()?;
        if parsed.host_str() != Some("accounts.google.com")
            || !parsed.query_pairs().any(|(k, _)| k == "client_id")
        {
            return None;
        }
        return Some(json!({"phase":"waiting","url":url}));
    }
    let url = "https://auth.openai.com/codex/device";
    let (_, rest) = text.split_once(url)?;
    let (lines, _) = rest.rsplit_once('\n')?;
    let code = lines.split_whitespace().find(|w| {
        w.split_once('-').is_some_and(|(a, b)| {
            [a, b].iter().all(|part| {
                (3..=6).contains(&part.len())
                    && part
                        .bytes()
                        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            })
        })
    })?;
    Some(json!({"phase":"waiting","url":url,"device":code}))
}
async fn read(mut pipe: impl AsyncRead + Unpin, tx: mpsc::Sender<Vec<u8>>) {
    let mut buf = [0; 2048];
    while let Ok(n) = pipe.read(&mut buf).await {
        if n == 0 || tx.send(buf[..n].to_vec()).await.is_err() {
            break;
        }
    }
}
async fn login(id: &str, key: &str, path: &Dir, mut rx: mpsc::Receiver<String>) -> Option<()> {
    let mut child = command(id, path)?
        .args([
            "login",
            if id == "agy" {
                "--no-browser"
            } else {
                "--device-auth"
            },
        ])
        .stdin(Stdio::piped())
        .spawn()
        .ok()?;
    // Child::wait closes stdin on its first poll. Keep the Google prompt open.
    let mut stdin = child.stdin.take();
    let (tx, mut chunks) = mpsc::channel(8);
    tokio::spawn(read(child.stdout.take()?, tx.clone()));
    tokio::spawn(read(child.stderr.take()?, tx));
    let mut raw = Vec::new();
    let mut ready = false;
    loop {
        tokio::select! {
            code = rx.recv() => {
                let mut input = stdin.take()?;
                input.write_all(format!("{}\n",code?).as_bytes()).await.ok()?;
            }
            data = chunks.recv() => {
                let Some(bytes) = data else { break };
                if ready { continue }
                raw.extend(bytes);
                if raw.len() > 32768 { return None }
                if let Some(state) = challenge(id, &String::from_utf8_lossy(&raw)) {
                    let mut all = SESSIONS.lock().await;
                    all.get_mut(id).filter(|s| s.key == key)?.state = state;
                    ready = true;
                }
            }
            result = child.wait() => {
                if !result.ok()?.success() { return None }
                break
            }
        }
    }
    if child.wait().await.ok()?.success() && connected(id, path).await {
        Some(())
    } else {
        None
    }
}
async fn worker(id: String, key: String, rx: mpsc::Receiver<String>) {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let path = store().join(format!(
        "{id}-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    #[cfg_attr(not(unix), allow(unused_mut))]
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    let created = builder.create(&path).is_ok();
    let ok = created
        && matches!(
            timeout(Duration::from_secs(600), login(&id, &key, &path, rx)).await,
            Ok(Some(()))
        );
    let mut all = SESSIONS.lock().await;
    if let Some(s) = all.get_mut(&id).filter(|s| s.key == key) {
        let current = store().join(&id);
        let old = path.with_extension("old");
        let mut linked = false;
        if ok && (!current.exists() || fs::rename(&current, &old).is_ok()) {
            linked = fs::rename(&path, &current).is_ok();
            if linked {
                let _ = fs::remove_dir_all(old);
            } else {
                let _ = fs::rename(old, current);
            }
        }
        s.state = json!({"phase":if linked{"connected"}else{"failed"}});
    }
    if created {
        let _ = fs::remove_dir_all(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn official_challenges_only() {
        let prompt = "https://auth.openai.com/codex/device\n\x1b[32mABCD-12345\x1b[0m\n";
        assert_eq!(challenge("codex", prompt).unwrap()["device"], "ABCD-12345");
        assert!(challenge("codex", "https://other.invalid/device\nAAAA-BBBBB\n").is_none());
        assert!(
            challenge(
                "agy",
                "https://accounts.google.com.example.org/?client_id=bad\n"
            )
            .is_none()
        );
        let google = "https://accounts.google.com/o/oauth2/auth?client_id=test&state=opaque";
        assert!(challenge("agy", google).is_none());
        assert_eq!(
            challenge("agy", &format!("{google}\nEnter code: ")).unwrap()["url"],
            google
        );
    }
    #[test]
    fn reject_foreign_origin() {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, "example.org".parse().unwrap());
        h.insert(header::ORIGIN, "https://other.org".parse().unwrap());
        assert!(!allowed(&h));
        h.insert(header::ORIGIN, "https://example.org".parse().unwrap());
        assert!(allowed(&h));
    }
}
