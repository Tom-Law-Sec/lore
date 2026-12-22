//! Rootless Bubblewrap (`bwrap`) code sandbox, interactive terminal & compiler checks
//! (LORE-BUILD.md §5, Phase 8 gate + v5 upgrades).
//!
//! Security boundary:
//! - `--unshare-all` (separate net, pid, ipc, uts, user, cgroup namespaces → NO network)
//! - `--die-with-parent --new-session --clearenv`
//! - Read-only binds for `/usr`, `/lib`, `/lib64`, `/bin`, `/etc/alternatives`,
//!   plus optional resolved Rust toolchain sysroot (`/opt/rust`) and `node` dir (`/opt/node`).
//!   Host `/home`, `/etc/passwd`, `~/.config/lore` are NEVER exposed.
//! - Writable tmpfs at `/tmp` (plus isolated lab directory bound at `/workspace` for terminal/analysis)
//! - Wall-clock timeout clamped to `1..=5s` (kills child on expiry)
//! - `prlimit` caps on processes, file size and core dumps; Python `-I` runs add
//!   `RLIMIT_AS` (128 MiB) and `RLIMIT_CPU`
//! - `bwrap` starts with an empty environment: `/proc/1/environ` shows its original one
//! - Stdout & stderr capped at 16 KiB each (compiler diagnostics capped at 4 KiB)

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::process::Command;

const MAX_OUTPUT_BYTES: usize = 16 * 1024;
const MAX_DIAG_BYTES: usize = 4 * 1024;
const BWRAP_BIN: &str = "/usr/bin/bwrap";
const PRLIMIT_BIN: &str = "/usr/bin/prlimit";
const PYTHON_BIN: &str = "/usr/bin/python3";
const BASH_BIN: &str = "/bin/bash";
const GPP_BIN: &str = "/usr/bin/g++";
const GCC_BIN: &str = "/usr/bin/gcc";

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SandboxLang {
    Python,
    JavaScript,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SandboxRequest {
    pub language: SandboxLang,
    pub code: String,
    #[serde(default)]
    pub test_code: String,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SandboxResult {
    pub passed: bool,
    pub exit_code: Option<i32>,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub duration_ms: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct TerminalExecRequest {
    pub command: String,
    #[serde(default)]
    pub session_id: Option<String>,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct TerminalExecResult {
    pub exit_code: i32,
    pub stdout: String,
    pub stderr: String,
    pub timed_out: bool,
    pub duration_ms: u64,
    pub cwd: String,
    pub tools_available: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CompilerCheckRequest {
    pub filename: String,
    pub code: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CompilerCheckResult {
    pub tool: String,
    pub passed: bool,
    pub diagnostics: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct WorkspaceRequest {
    pub course_slug: String,
    #[serde(default)]
    pub language: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct WorkspaceResponse {
    pub slug: String,
    pub host_path: String,
    pub vscode_ssh_uri: String,
    pub vscode_local_uri: String,
    pub files: Vec<String>,
}

async fn read_capped<R: tokio::io::AsyncRead + Unpin>(mut reader: R, cap: usize) -> String {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 8192];
    loop {
        match reader.read(&mut chunk).await {
            Ok(0) | Err(_) => break,
            // Keep draining past the cap. Closing the pipe would kill a program
            // that is still printing and report a correct one as failed.
            Ok(n) => {
                let remaining = cap.saturating_sub(buf.len());
                buf.extend_from_slice(&chunk[..n.min(remaining)]);
            }
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

/// Remember a successful lookup. Asking rustup starts a process on every run.
/// A miss is retried, so a tool installed later is found without a restart.
fn cached(slot: &OnceLock<PathBuf>, find: impl FnOnce() -> Option<PathBuf>) -> Option<PathBuf> {
    if let Some(path) = slot.get().filter(|p| p.exists()) {
        return Some(path.clone());
    }
    let found = find()?;
    let _ = slot.set(found.clone());
    Some(found)
}

fn find_node_bin() -> Option<String> {
    static NODE: OnceLock<PathBuf> = OnceLock::new();
    cached(&NODE, || locate_node().map(PathBuf::from)).map(|p| p.to_string_lossy().into_owned())
}

/// Find the host `node` binary path if installed.
fn locate_node() -> Option<String> {
    let candidates = ["/usr/bin/node", "/usr/local/bin/node"];
    for path in candidates {
        if Path::new(path).exists() {
            return Some(path.to_string());
        }
    }
    if let Ok(out) = std::process::Command::new("which").arg("node").output()
        && out.status.success()
    {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !s.is_empty() && Path::new(&s).exists() {
            return std::fs::canonicalize(s)
                .ok()
                .map(|p| p.to_string_lossy().into_owned());
        }
    }
    // A user service may not source NVM's interactive shell setup.
    let versions = PathBuf::from(std::env::var_os("HOME")?).join(".nvm/versions/node");
    std::fs::read_dir(versions)
        .ok()?
        .flatten()
        .map(|d| d.path().join("bin/node"))
        .filter(|p| p.is_file())
        .max()
        .map(|p| p.to_string_lossy().into_owned())
}

/// Find the host `node` parent directory when outside `/usr` or `/bin`.
pub(crate) fn find_node_bin_dir() -> Option<PathBuf> {
    let node_path = find_node_bin()?;
    let parent = Path::new(&node_path).parent()?;
    if parent.starts_with("/usr") || parent.starts_with("/bin") {
        None
    } else {
        Some(parent.to_path_buf())
    }
}

/// Resolve the active rustup toolchain sysroot (e.g. `~/.rustup/toolchains/<triple>`)
/// so `bwrap` can `--ro-bind` it cleanly to `/opt/rust` WITHOUT exposing `/home`.
fn find_rust_sysroot() -> Option<PathBuf> {
    static RUST: OnceLock<PathBuf> = OnceLock::new();
    cached(&RUST, locate_rust_sysroot)
}

fn locate_rust_sysroot() -> Option<PathBuf> {
    let rustc_candidates = ["rustc"];
    for bin in rustc_candidates {
        if let Ok(out) = std::process::Command::new(bin)
            .args(["--print", "sysroot"])
            .output()
            && out.status.success()
        {
            let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
            let p = PathBuf::from(&raw);
            if p.join("bin/rustc").exists() {
                return Some(p);
            }
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        let tc_dir = Path::new(&home).join(".rustup/toolchains");
        if let Ok(entries) = std::fs::read_dir(tc_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.join("bin/rustc").exists() {
                    return Some(p);
                }
            }
        }
    }
    None
}

/// Return the list of real compilers/runtimes available to the sandbox.
pub fn available_tools() -> Vec<String> {
    let mut tools = Vec::new();
    if find_rust_sysroot().is_some() {
        tools.push("rustc".into());
    }
    if Path::new(GPP_BIN).exists() {
        tools.push("g++".into());
    }
    if Path::new(GCC_BIN).exists() {
        tools.push("gcc".into());
    }
    if Path::new(PYTHON_BIN).exists() {
        tools.push("python3".into());
    }
    if find_node_bin().is_some() {
        tools.push("node".into());
    }
    tools
}

/// Build the hardened rootless `bwrap` base command args.
/// Never binds `/home`, `/etc/passwd`, `~/.config/lore`, or enables networking.
fn bwrap_base_args(
    cmd: &mut Command,
    rust_sysroot: Option<&Path>,
    node_dir: Option<&Path>,
    workspace_host_dir: Option<&Path>,
) {
    cmd.env_clear()
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .args([
            "--unshare-all",
            "--die-with-parent",
            "--new-session",
            "--clearenv",
            "--ro-bind",
            "/usr",
            "/usr",
            "--ro-bind",
            "/lib",
            "/lib",
            "--ro-bind",
            "/bin",
            "/bin",
        ]);
    if Path::new("/lib64").exists() {
        cmd.args(["--ro-bind", "/lib64", "/lib64"]);
    }
    if Path::new("/etc/alternatives").exists() {
        cmd.args(["--ro-bind", "/etc/alternatives", "/etc/alternatives"]);
    }
    if let Some(sysroot) = rust_sysroot
        && let Some(s) = sysroot.to_str()
    {
        cmd.args(["--ro-bind", s, "/opt/rust"]);
    }
    if let Some(nd) = node_dir
        && let Some(s) = nd.to_str()
    {
        cmd.args(["--ro-bind", s, "/opt/node"]);
    }
    cmd.args([
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--tmpfs",
        "/tmp",
        "--setenv",
        "PATH",
        "/opt/rust/bin:/opt/node:/usr/bin:/bin",
        "--setenv",
        "HOME",
        "/tmp",
        "--setenv",
        "TMPDIR",
        "/tmp",
        "--setenv",
        "TERM",
        "xterm-256color",
    ]);
    if let Some(ws) = workspace_host_dir
        && let Some(s) = ws.to_str()
    {
        cmd.args(["--bind", s, "/workspace", "--chdir", "/workspace"]);
    } else {
        cmd.args(["--chdir", "/tmp"]);
    }
    cmd.args([
        "--",
        PRLIMIT_BIN,
        "--nproc=128",
        "--fsize=67108864",
        "--core=0",
    ]);
}

async fn run_bwrap_child(
    mut cmd: Command,
    timeout_secs: u64,
    cap: usize,
) -> (bool, Option<i32>, String, String) {
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);
    let _slot = SLOTS.acquire().await;
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            return (
                false,
                None,
                String::new(),
                format!("sandbox spawn failed: {e}"),
            );
        }
    };

    // Read while the program runs. Output larger than the pipe would otherwise
    // block it until the timeout.
    let stdout = child
        .stdout
        .take()
        .map(|r| tokio::spawn(read_capped(r, cap)));
    let stderr = child
        .stderr
        .take()
        .map(|r| tokio::spawn(read_capped(r, cap)));

    let wait_res = tokio::time::timeout(Duration::from_secs(timeout_secs), child.wait()).await;
    let (timed_out, exit_code) = match wait_res {
        Ok(Ok(status)) => (false, status.code()),
        Ok(Err(_)) => (false, None),
        Err(_) => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            (true, None)
        }
    };

    let mut output = [String::new(), String::new()];
    for (text, task) in output.iter_mut().zip([stdout, stderr]) {
        if let Some(task) = task {
            *text = task.await.unwrap_or_default();
        }
    }
    let [stdout, stderr] = output;
    (timed_out, exit_code, stdout, stderr)
}

/// Sanitize a slug/session identifier strictly to lowercase `[a-z0-9-]`.
pub fn sanitize_slug(raw: &str, fallback: &str, allow_underscore: bool) -> String {
    let mut out = String::with_capacity(raw.len().min(32));
    let mut last_dash = false;
    for ch in raw.trim().chars() {
        let lower = ch.to_ascii_lowercase();
        let valid = lower.is_ascii_alphanumeric() || (allow_underscore && lower == '_');
        if valid {
            out.push(lower);
            last_dash = false;
        } else if !out.is_empty() && !last_dash && (lower == '-' || lower == ' ' || lower == '_') {
            out.push('-');
            last_dash = true;
        }
        if out.len() >= 32 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed
    }
}

/// The sandbox can write to this folder. `create_new` refuses a link planted
/// there, even a dangling one, so the server never writes through it.
fn seed_file(path: &Path, text: &str) {
    use std::io::Write;
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path);
    if let Ok(mut file) = file {
        let _ = file.write_all(text.as_bytes());
    }
}

fn seed_practice_files(dir: &Path, title: &str, lang_hint: Option<&str>) -> Vec<String> {
    let _ = std::fs::create_dir_all(dir);
    let readme = dir.join("README.md");
    seed_file(
        &readme,
        &format!(
            "# {title}\n\nIsolated Lore practice workspace.\n\nTry:\n- `rustc --edition 2024 main.rs -o /tmp/main && /tmp/main`\n- `g++ -std=c++20 -Wall -Wextra main.cpp -o /tmp/app && /tmp/app`\n- `python3 script.py`\n"
        ),
    );
    let want_cpp = lang_hint
        .map(|l| l.to_lowercase().contains("c++") || l.to_lowercase().contains("cpp"))
        .unwrap_or(false)
        || title.contains("cpp");
    let want_py = lang_hint
        .map(|l| l.to_lowercase().contains("python"))
        .unwrap_or(false)
        || title.contains("python");
    let want_js = lang_hint
        .map(|l| l.to_lowercase().contains("js") || l.to_lowercase().contains("javascript"))
        .unwrap_or(false);

    let main_rs = dir.join("main.rs");
    if !want_cpp && !want_py && !want_js || title == "default" {
        seed_file(
            &main_rs,
            "fn main() {\n    let message = String::from(\"Hello from Lore!\");\n    println!(\"{message}\");\n}\n",
        );
    }
    let main_cpp = dir.join("main.cpp");
    if want_cpp || title == "default" {
        seed_file(
            &main_cpp,
            "#include <iostream>\n#include <string>\n\nint main() {\n    std::string message = \"Hello from Lore C++!\";\n    std::cout << message << '\\n';\n    return 0;\n}\n",
        );
    }
    let script_py = dir.join("script.py");
    if want_py || title == "default" {
        seed_file(
            &script_py,
            "def greet(name: str) -> str:\n    return f\"Hello, {name}!\"\n\nif __name__ == \"__main__\":\n    print(greet(\"Lore\"))\n",
        );
    }
    let index_js = dir.join("index.js");
    if want_js {
        seed_file(
            &index_js,
            "function add(a, b) {\n  return a + b;\n}\nconsole.log('add(2, 3) =', add(2, 3));\n",
        );
    }

    let mut files = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if let Some(name) = entry.file_name().to_str() {
                files.push(name.to_string());
            }
        }
    }
    files.sort();
    files
}

/// Execute untrusted learner code inside a rootless, networkless `bwrap` sandbox.
pub async fn run_sandbox(req: &SandboxRequest) -> SandboxResult {
    let start = Instant::now();
    if !Path::new(BWRAP_BIN).exists() {
        return SandboxResult {
            passed: false,
            exit_code: None,
            stdout: String::new(),
            stderr: "bubblewrap (bwrap) not installed on host".into(),
            timed_out: false,
            duration_ms: 0,
        };
    }

    let timeout_secs = req.timeout_secs.unwrap_or(3).clamp(1, 5);
    let node_dir = find_node_bin_dir();
    let mut cmd = Command::new(BWRAP_BIN);
    bwrap_base_args(&mut cmd, None, node_dir.as_deref(), None);

    match req.language {
        SandboxLang::Python => {
            if !Path::new(PYTHON_BIN).exists() {
                return SandboxResult {
                    passed: false,
                    exit_code: None,
                    stdout: String::new(),
                    stderr: "python3 not installed on host".into(),
                    timed_out: false,
                    duration_ms: 0,
                };
            }
            let script = format!("{}\n{}\n", req.code, req.test_code);
            cmd.arg("--as=134217728")
                .arg(format!("--cpu={timeout_secs}"))
                .args(["--", PYTHON_BIN, "-I", "-c", &script]);
        }
        SandboxLang::JavaScript => {
            let Some(node_path) = find_node_bin() else {
                return SandboxResult {
                    passed: false,
                    exit_code: None,
                    stdout: String::new(),
                    stderr: "node runtime not available on host".into(),
                    timed_out: false,
                    duration_ms: 0,
                };
            };
            let script = format!("{}\n{}\n", req.code, req.test_code);
            let inner_node = if node_dir.is_some() {
                format!(
                    "/opt/node/{}",
                    Path::new(&node_path)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                )
            } else {
                node_path
            };
            cmd.args(["--", &inner_node, "--max-old-space-size=64", "-e", &script]);
        }
    }

    let (timed_out, exit_code, stdout, stderr) =
        run_bwrap_child(cmd, timeout_secs, MAX_OUTPUT_BYTES).await;
    SandboxResult {
        passed: !timed_out && exit_code == Some(0),
        exit_code,
        stdout,
        stderr,
        timed_out,
        duration_ms: start.elapsed().as_millis() as u64,
    }
}

/// Run an interactive shell command inside a rootless, networkless `bwrap` session.
/// Fails closed if `/usr/bin/bwrap` is absent (never falls back to host bash).
pub async fn exec_terminal_command(req: &TerminalExecRequest) -> TerminalExecResult {
    let start = Instant::now();
    let tools = available_tools();
    if !Path::new(BWRAP_BIN).exists() {
        return TerminalExecResult {
            exit_code: 126,
            stdout: String::new(),
            stderr: "bubblewrap (bwrap) not installed on host — refusing unsandboxed exec".into(),
            timed_out: false,
            duration_ms: 0,
            cwd: "/workspace".into(),
            tools_available: tools,
        };
    }

    let session = sanitize_slug(
        req.session_id.as_deref().unwrap_or("default"),
        "default",
        true,
    );
    // Not in /tmp. Another local account could plant a link there first, and the
    // learner's files would vanish on reboot.
    let session_dir = std::env::var_os("HOME")
        .map(|home| PathBuf::from(home).join(".local/share/lore"))
        .unwrap_or_else(std::env::temp_dir)
        .join("terminal")
        .join(&session);
    seed_practice_files(&session_dir, &session, None);

    let timeout_secs = req.timeout_secs.unwrap_or(5).clamp(1, 5);
    let rust_sysroot = find_rust_sysroot();
    let node_dir = find_node_bin_dir();

    let mut cmd = Command::new(BWRAP_BIN);
    bwrap_base_args(
        &mut cmd,
        rust_sysroot.as_deref(),
        node_dir.as_deref(),
        Some(&session_dir),
    );
    cmd.args(["--", BASH_BIN, "-c", &req.command]);

    let (timed_out, exit_code, stdout, stderr) =
        run_bwrap_child(cmd, timeout_secs, MAX_OUTPUT_BYTES).await;
    let code = if timed_out {
        124
    } else {
        exit_code.unwrap_or(1)
    };
    let final_stderr = if timed_out && stderr.is_empty() {
        format!("Command timed out after {timeout_secs}s inside sandbox.")
    } else {
        stderr
    };
    TerminalExecResult {
        exit_code: code,
        stdout,
        stderr: final_stderr,
        timed_out,
        duration_ms: start.elapsed().as_millis() as u64,
        cwd: "/workspace".into(),
        tools_available: tools,
    }
}

/// Execute a complete program with no stdin. Only fixed commands enter the shell.
pub async fn run_program(filename: &str, code: &str) -> Option<SandboxResult> {
    let start = Instant::now();
    let command = match filename.rsplit('.').next()? {
        "rs" => "rustc --edition 2024 main -o /tmp/task && /tmp/task",
        "c" => "gcc -x c main -o /tmp/task && /tmp/task",
        "cc" | "cpp" | "cxx" => "g++ -std=c++20 -x c++ main -o /tmp/task && /tmp/task",
        "py" => "python3 -I main",
        "js" => "node --max-old-space-size=64 main",
        _ => return None,
    };
    let dir = std::env::temp_dir().join(format!(
        "lore-run-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_nanos()
    ));
    std::fs::create_dir(&dir).ok()?;
    let result = async {
        std::fs::write(dir.join("main"), code).ok()?;
        let mut cmd = Command::new(BWRAP_BIN);
        bwrap_base_args(
            &mut cmd,
            find_rust_sysroot().as_deref(),
            find_node_bin_dir().as_deref(),
            Some(&dir),
        );
        cmd.args(["--", BASH_BIN, "-c", command]);
        let (timed_out, exit_code, stdout, stderr) =
            run_bwrap_child(cmd, 5, MAX_OUTPUT_BYTES).await;
        Some(SandboxResult {
            passed: !timed_out && exit_code == Some(0),
            exit_code,
            stdout,
            stderr,
            timed_out,
            duration_ms: start.elapsed().as_millis() as u64,
        })
    }
    .await;
    let _ = std::fs::remove_dir_all(dir);
    result
}

/// Run real server-side compiler/syntax checks inside rootless `bwrap` for
/// supported source extensions (`.rs`, `.cpp`/`.cc`/`.cxx`, `.c`, `.py`, `.js`).
pub async fn analyze_source_code(filename: &str, code: &str) -> Option<CompilerCheckResult> {
    if !Path::new(BWRAP_BIN).exists() {
        return None;
    }
    let ext = filename
        .rsplit('.')
        .next()
        .filter(|_| filename.contains('.'))
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    let rust_sysroot = find_rust_sysroot();
    let node_dir = find_node_bin_dir();

    let (tool, target_name, args): (String, &str, Vec<String>) = match ext.as_str() {
        "rs" => {
            rust_sysroot.as_ref()?;
            (
                "rustc".into(),
                "input.rs",
                vec![
                    "/opt/rust/bin/rustc".into(),
                    "--edition".into(),
                    "2024".into(),
                    "--crate-type".into(),
                    "lib".into(),
                    "--emit=metadata".into(),
                    "-o".into(),
                    "/tmp/check.rmeta".into(),
                    "/workspace/input.rs".into(),
                ],
            )
        }
        "cpp" | "cc" | "cxx" => {
            if !Path::new(GPP_BIN).exists() {
                return None;
            }
            (
                "g++".into(),
                "input.cpp",
                vec![
                    GPP_BIN.into(),
                    "-fsyntax-only".into(),
                    "-Wall".into(),
                    "-Wextra".into(),
                    "-std=c++20".into(),
                    "/workspace/input.cpp".into(),
                ],
            )
        }
        "c" => {
            if !Path::new(GCC_BIN).exists() {
                return None;
            }
            (
                "gcc".into(),
                "input.c",
                vec![
                    GCC_BIN.into(),
                    "-fsyntax-only".into(),
                    "-Wall".into(),
                    "-Wextra".into(),
                    "/workspace/input.c".into(),
                ],
            )
        }
        "py" => {
            if !Path::new(PYTHON_BIN).exists() {
                return None;
            }
            (
                "python3".into(),
                "input.py",
                vec![
                    PYTHON_BIN.into(),
                    "-I".into(),
                    "-m".into(),
                    "py_compile".into(),
                    "/workspace/input.py".into(),
                ],
            )
        }
        "js" => {
            let node_path = find_node_bin()?;
            let inner_node = if node_dir.is_some() {
                format!(
                    "/opt/node/{}",
                    Path::new(&node_path)
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                )
            } else {
                node_path
            };
            (
                "node".into(),
                "input.js",
                vec![inner_node, "--check".into(), "/workspace/input.js".into()],
            )
        }
        _ => return None,
    };

    let unique = format!(
        "lore-check-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    );
    let temp_dir = std::env::temp_dir().join(unique);
    if std::fs::create_dir_all(&temp_dir).is_err() {
        return None;
    }
    let src_path = temp_dir.join(target_name);
    if std::fs::write(&src_path, code).is_err() {
        let _ = std::fs::remove_dir_all(&temp_dir);
        return None;
    }

    let mut cmd = Command::new(BWRAP_BIN);
    bwrap_base_args(
        &mut cmd,
        rust_sysroot.as_deref(),
        node_dir.as_deref(),
        Some(&temp_dir),
    );
    cmd.arg("--").args(&args);

    let (timed_out, exit_code, stdout, stderr) = run_bwrap_child(cmd, 5, MAX_DIAG_BYTES).await;
    let _ = std::fs::remove_dir_all(&temp_dir);

    let mut diag = String::new();
    if timed_out {
        diag.push_str("Compiler check timed out after 5s.");
    } else {
        if !stderr.trim().is_empty() {
            diag.push_str(stderr.trim());
        }
        if !stdout.trim().is_empty() {
            if !diag.is_empty() {
                diag.push('\n');
            }
            diag.push_str(stdout.trim());
        }
    }
    // Compilers quote with multi-byte characters. Cutting inside one panics.
    diag.truncate(diag.floor_char_boundary(MAX_DIAG_BYTES));

    Some(CompilerCheckResult {
        tool,
        passed: !timed_out && exit_code == Some(0),
        diagnostics: diag,
    })
}

/// Safely scaffold a per-course lab workspace under `LORE_LABS_DIR` or
/// `~/projects/lore-labs/<sanitized_slug>/` for "Open in VS Code" Remote-SSH.
pub fn ensure_lab_workspace(req: &WorkspaceRequest) -> Result<WorkspaceResponse, String> {
    let slug = sanitize_slug(&req.course_slug, "general-lab", false);
    let base_dir = if let Ok(raw) = std::env::var("LORE_LABS_DIR")
        && !raw.trim().is_empty()
    {
        PathBuf::from(raw)
    } else {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/nonexistent".into());
        PathBuf::from(home).join("projects/lore-labs")
    };

    std::fs::create_dir_all(&base_dir).map_err(|e| format!("create base labs dir: {e}"))?;
    let ws_dir = base_dir.join(&slug);
    std::fs::create_dir_all(&ws_dir).map_err(|e| format!("create lab workspace: {e}"))?;

    let canon_base =
        std::fs::canonicalize(&base_dir).map_err(|e| format!("canonicalize base dir: {e}"))?;
    let canon_ws =
        std::fs::canonicalize(&ws_dir).map_err(|e| format!("canonicalize workspace: {e}"))?;
    if !canon_ws.starts_with(&canon_base) {
        return Err("Refusing path outside labs base directory".into());
    }

    let files = seed_practice_files(&canon_ws, &slug, req.language.as_deref());
    let host_path = canon_ws.to_string_lossy().into_owned();
    Ok(WorkspaceResponse {
        slug,
        vscode_ssh_uri: format!("vscode://vscode-remote/ssh-remote+lore-host{host_path}"),
        vscode_local_uri: format!("vscode://file{host_path}"),
        host_path,
        files,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn programs_run_with_real_compilers_and_report_failures() {
        for (name, code) in [
            ("main.rs", r#"fn main(){println!("42");}"#),
            ("main.py", "print(42)"),
            ("main.js", "console.log(42)"),
            ("main.c", "#include <stdio.h>\nint main(){puts(\"42\");}"),
            (
                "main.cpp",
                "#include <iostream>\nint main(){std::cout<<42;}",
            ),
        ] {
            let run = run_program(name, code).await.unwrap();
            assert!(run.passed, "{name}: {}", run.stderr);
            assert_eq!(run.stdout.trim(), "42");
        }
        assert!(
            !run_program("main.rs", "fn main(){ bad(); }")
                .await
                .unwrap()
                .passed
        );
        assert!(run_program("notes.md", "hello").await.is_none());
    }

    #[tokio::test]
    async fn sandbox_runs_valid_python_with_tests() {
        let res = run_sandbox(&SandboxRequest {
            language: SandboxLang::Python,
            code: "def add(a, b):\n    return a + b".into(),
            test_code: "assert add(2, 3) == 5\nprint('ok-sum')".into(),
            timeout_secs: Some(3),
        })
        .await;
        assert!(res.passed, "expected pass, got {res:?}");
        assert_eq!(res.exit_code, Some(0));
        assert!(res.stdout.contains("ok-sum"));
    }

    #[tokio::test]
    async fn sandbox_has_no_network() {
        let res = run_sandbox(&SandboxRequest {
            language: SandboxLang::Python,
            code: "import socket\ns = socket.create_connection(('1.1.1.1', 80), timeout=1)".into(),
            test_code: String::new(),
            timeout_secs: Some(2),
        })
        .await;
        assert!(!res.passed, "network must be blocked: {res:?}");
        assert!(
            res.stderr.contains("Network is unreachable") || res.stderr.contains("OSError"),
            "expected network error, got: {}",
            res.stderr
        );
    }

    #[tokio::test]
    async fn sandbox_hides_host_filesystem() {
        let res = run_sandbox(&SandboxRequest {
            language: SandboxLang::Python,
            code: "import os\nassert not os.path.exists('/home'), 'home exposed'\nassert not os.path.exists('/etc/passwd'), 'etc exposed'\nprint('isolated')".into(),
            test_code: String::new(),
            timeout_secs: Some(2),
        })
        .await;
        assert!(res.passed, "host paths must be hidden: {res:?}");
        assert!(res.stdout.contains("isolated"));
    }

    #[tokio::test]
    async fn sandbox_blocks_writes_outside_tmp() {
        let res = run_sandbox(&SandboxRequest {
            language: SandboxLang::Python,
            code: "open('/usr/lore_escape_test', 'w').write('bad')".into(),
            test_code: String::new(),
            timeout_secs: Some(2),
        })
        .await;
        assert!(!res.passed, "write to /usr must fail: {res:?}");
        assert!(res.stderr.contains("Read-only") || res.stderr.contains("OSError"));
    }

    #[tokio::test]
    async fn large_output_is_capped_without_failing_the_program() {
        let (mut tx, rx) = tokio::io::duplex(1024);
        let writer = tokio::spawn(async move {
            use tokio::io::AsyncWriteExt;
            tx.write_all(&[b'x'; 200_000]).await
        });
        assert_eq!(read_capped(rx, 16).await, "x".repeat(16));
        assert!(writer.await.unwrap().is_ok(), "the program must not stall");
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn sandbox_survives_large_output_and_hides_the_server_environment() {
        unsafe { std::env::set_var("LORE_SANDBOX_CANARY", "do-not-leak") };
        let run = run_program("main.py", "print('x' * 300000)").await.unwrap();
        assert!(run.passed && !run.timed_out, "{}", run.stderr);
        assert_eq!(run.stdout.len(), MAX_OUTPUT_BYTES);
        let env = exec_terminal_command(&TerminalExecRequest {
            command: "cat /proc/*/environ | tr '\\0' '\\n'".into(),
            session_id: Some("test-env".into()),
            timeout_secs: Some(3),
        })
        .await;
        assert!(!env.stdout.contains("do-not-leak"), "{}", env.stdout);
        assert!(env.stdout.contains("HOME=/tmp"), "{env:?}");
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn python_keeps_future_imports_and_line_numbers() {
        let res = run_sandbox(&SandboxRequest {
            language: SandboxLang::Python,
            code: "from __future__ import annotations\nraise ValueError('here')".into(),
            test_code: String::new(),
            timeout_secs: Some(2),
        })
        .await;
        assert!(res.stderr.contains("line 2"), "{}", res.stderr);
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn links_planted_in_the_terminal_are_not_followed_by_the_server() {
        let outside = std::env::temp_dir().join(format!("lore-escape-{}", std::process::id()));
        let _ = std::fs::remove_file(&outside);
        let run = |command: String| async move {
            exec_terminal_command(&TerminalExecRequest {
                command,
                session_id: Some("test-link".into()),
                timeout_secs: Some(3),
            })
            .await
        };
        let planted = run(format!("ln -sfn {} README.md", outside.display())).await;
        assert_eq!(planted.exit_code, 0, "{planted:?}");
        run("true".into()).await;
        assert!(!outside.exists(), "the server wrote outside the sandbox");
        let edited = run("rm README.md; echo mine > README.md".into()).await;
        assert_eq!(edited.exit_code, 0, "{edited:?}");
        assert_eq!(run("cat README.md".into()).await.stdout, "mine\n");
    }

    #[tokio::test]
    async fn sandbox_kills_infinite_loop() {
        let res = run_sandbox(&SandboxRequest {
            language: SandboxLang::Python,
            code: "while True:\n    pass".into(),
            test_code: String::new(),
            timeout_secs: Some(1),
        })
        .await;
        assert!(res.timed_out, "infinite loop must time out: {res:?}");
        assert!(!res.passed);
    }

    #[tokio::test]
    async fn terminal_exec_runs_compilers_and_isolates_home_and_network() {
        let ver = exec_terminal_command(&TerminalExecRequest {
            command: "rustc --version && g++ --version | head -n 1 && python3 --version".into(),
            session_id: Some("test-ver".into()),
            timeout_secs: Some(5),
        })
        .await;
        assert_eq!(ver.exit_code, 0, "expected compiler versions, got {ver:?}");
        assert!(
            ver.stdout.contains("rustc"),
            "missing rustc: {}",
            ver.stdout
        );
        assert!(ver.stdout.contains("g++"), "missing g++: {}", ver.stdout);
        assert!(
            ver.stdout.contains("Python"),
            "missing python: {}",
            ver.stdout
        );

        let home_check = exec_terminal_command(&TerminalExecRequest {
            command: "ls /home".into(),
            session_id: Some("test-iso".into()),
            timeout_secs: Some(2),
        })
        .await;
        assert_ne!(
            home_check.exit_code, 0,
            "/home must NOT be exposed: {home_check:?}"
        );

        let net_check = exec_terminal_command(&TerminalExecRequest {
            command:
                "python3 -c \"import socket; socket.create_connection(('1.1.1.1', 80), timeout=1)\""
                    .into(),
            session_id: Some("test-net".into()),
            timeout_secs: Some(2),
        })
        .await;
        assert_ne!(
            net_check.exit_code, 0,
            "network must be blocked: {net_check:?}"
        );
    }

    #[tokio::test]
    async fn analyze_source_code_catches_real_rust_and_cpp_errors() {
        let bad_rs = analyze_source_code("bad.rs", "pub fn broken() { let x: i32 = \"oops\"; }")
            .await
            .expect("rustc check should run");
        assert_eq!(bad_rs.tool, "rustc");
        assert!(!bad_rs.passed, "expected rust error: {bad_rs:?}");
        assert!(
            bad_rs.diagnostics.contains("mismatched types"),
            "expected mismatched types diag, got: {}",
            bad_rs.diagnostics
        );

        let good_rs = analyze_source_code("good.rs", "pub fn add(a: i32, b: i32) -> i32 { a + b }")
            .await
            .expect("rustc check should run");
        assert!(good_rs.passed, "expected valid rust to pass: {good_rs:?}");

        let bad_cpp = analyze_source_code("bad.cpp", "int main() { int x = ; return x; }")
            .await
            .expect("g++ check should run");
        assert_eq!(bad_cpp.tool, "g++");
        assert!(!bad_cpp.passed, "expected g++ error: {bad_cpp:?}");
        assert!(
            bad_cpp.diagnostics.to_lowercase().contains("error"),
            "expected g++ error diag, got: {}",
            bad_cpp.diagnostics
        );

        let good_cpp = analyze_source_code("good.cpp", "int add(int a, int b) { return a + b; }")
            .await
            .expect("g++ check should run");
        assert!(good_cpp.passed, "expected valid cpp to pass: {good_cpp:?}");
    }

    #[test]
    fn ensure_lab_workspace_sanitizes_slug_and_prevents_traversal() {
        let tmp_base =
            std::env::temp_dir().join(format!("lore-labs-ws-test-{}", std::process::id()));
        unsafe {
            std::env::set_var("LORE_LABS_DIR", &tmp_base);
        }
        let ws = ensure_lab_workspace(&WorkspaceRequest {
            course_slug: "../../etc/passwd".into(),
            language: Some("rust".into()),
        })
        .expect("workspace creation should succeed safely");
        assert!(!ws.slug.contains(".."));
        assert!(!ws.slug.contains('/'));
        assert!(
            ws.host_path
                .starts_with(&tmp_base.to_string_lossy().into_owned())
        );
        assert!(
            ws.vscode_ssh_uri
                .starts_with("vscode://vscode-remote/ssh-remote+lore-host")
        );
        assert!(ws.files.iter().any(|f| f == "main.rs"));

        let _ = std::fs::remove_dir_all(&tmp_base);
        unsafe {
            std::env::remove_var("LORE_LABS_DIR");
        }
    }
}
