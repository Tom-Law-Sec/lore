//! Interactive Labs screen (`/labs`, Phase 8 + v4 + v5 upgrades):
//! 1. **Write code** — JS challenge executed in a throwaway browser worker;
//!    Python/Rust execute via `POST /api/sandbox/run` (rootless `bwrap`).
//! 2. **Full Interactive Practice Terminal** — command history (↑/↓), Enter
//!    submit, Clear, Expand/Fullscreen, quick command chips, backed by real
//!    rootless `bwrap` (`POST /api/terminal/exec`) with offline preview fallback,
//!    plus **Open in VS Code** (`vscode://vscode-remote/ssh-remote+lore-host/...`).
//! 3. **Pip Spyglass Code Inspector & File Review** — inspects uploaded or
//!    pasted source files with Pip walking & scanning line-by-line via spyglass,
//!    calling `POST /api/review/submission` for real server `rustc`/`g++`/`gcc`/
//!    `python3`/`node` diagnostics (falling back cleanly to local static checks).
//! 4. **Speaking drill** — local voice reference and recorded phrase review.
//! 5. **Cyber lab task** — disposable local targets only (Wireshark pcap).

use leptos::prelude::*;
use lore_core::{SubmissionReview, review_submission_locally};
use serde::Deserialize;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::*;

use crate::components::{Icon, PipCodeInspector};
use crate::state::{extract_api_error, lore_fetch_json, resolve_api_url, use_course_catalog};

#[wasm_bindgen(inline_js = "
// A worker has no page, storage or session, and an endless loop can be stopped.
export function lore_run_js_challenge(code, cb) {
    const url = URL.createObjectURL(new Blob([code, '\\n;postMessage(add(2, 3));'], { type: 'text/javascript' }));
    const worker = new Worker(url);
    const done = (text) => {
        clearTimeout(timer);
        worker.terminate();
        URL.revokeObjectURL(url);
        cb(text);
    };
    const timer = setTimeout(() => done('ERROR: Stopped after 2 seconds. Look for an endless loop.'), 2000);
    worker.onmessage = (e) => done(e.data === 5 ? 'PASS: add(2, 3) === 5' : 'FAIL: expected 5, got ' + String(e.data));
    worker.onerror = (e) => { e.preventDefault(); done('ERROR: ' + (e.message || 'The code could not run.')); };
}
export function lore_read_uploaded_file(inputId, cb) {
    const input = document.getElementById(inputId);
    if (!input || !input.files || input.files.length === 0) return;
    const file = input.files[0];
    const reader = new FileReader();
    reader.onload = function() {
        const buf = new Uint8Array(reader.result || new ArrayBuffer(0));
        const head = Array.from(buf.slice(0, 16));
        const dec = new TextDecoder('utf-8', { fatal: false });
        const preview = dec.decode(buf.slice(0, 65536));
        cb(file.name, preview, head);
    };
    reader.readAsArrayBuffer(file);
}
export function lore_prefers_reduced_motion() {
    try {
        return window.matchMedia && window.matchMedia('(prefers-reduced-motion: reduce)').matches;
    } catch (_) {
        return false;
    }
}
export function lore_schedule_timeout(ms, cb) {
    setTimeout(cb, ms);
}
export function lore_copy_text(text) {
    try {
        if (navigator.clipboard && navigator.clipboard.writeText) {
            navigator.clipboard.writeText(text).catch(() => {});
        }
    } catch (_) {}
}
")]
extern "C" {
    fn lore_run_js_challenge(code: &str, cb: &Closure<dyn FnMut(String)>);
    fn lore_read_uploaded_file(input_id: &str, cb: &Closure<dyn FnMut(String, String, Vec<u8>)>);
    fn lore_prefers_reduced_motion() -> bool;
    fn lore_schedule_timeout(ms: u32, cb: &Closure<dyn FnMut()>);
    fn lore_copy_text(text: &str);
}

#[derive(Deserialize)]
struct TerminalExecDto {
    exit_code: i32,
    stdout: String,
    stderr: String,
    duration_ms: u64,
}

#[derive(Deserialize)]
struct WorkspaceDto {
    host_path: String,
    vscode_ssh_uri: String,
    files: Vec<String>,
}

fn slugify_course(title: &str) -> String {
    let mut out = String::new();
    let mut dash = false;
    for ch in title.trim().chars() {
        let low = ch.to_ascii_lowercase();
        if low.is_ascii_alphanumeric() {
            out.push(low);
            dash = false;
        } else if !out.is_empty() && !dash {
            out.push('-');
            dash = true;
        }
        if out.len() >= 28 {
            break;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "general-lab".into()
    } else {
        trimmed
    }
}

fn hex_encode_bytes(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn sample_code_for_file(filename: &str) -> &'static str {
    match filename {
        "main.cpp" => {
            "#include <iostream>\n#include <vector>\n\nint main() {\n    std::vector<int> nums = {1, 2, 3};\n    std::cout << nums.size() << '\\n';\n    return 0;\n}"
        }
        "script.py" => "def add(a: int, b: int) -> int:\n    return a + b\n\nprint(add(2, 3))",
        _ => {
            "fn main() {\n    let items = vec![1, 2, 3];\n    let first = items.first().unwrap();\n    println!(\"first = {first}\");\n}"
        }
    }
}

#[component]
pub fn LabsPage() -> impl IntoView {
    let catalog = use_course_catalog();
    let course_slug = Memo::new(move |_| slugify_course(&catalog.get().active_course().title));
    let vscode_uri = RwSignal::new(format!(
        "vscode://vscode-remote/ssh-remote+lore-host/home/learner/projects/lore-labs/{}",
        course_slug.get_untracked()
    ));
    let vscode_status = RwSignal::new(String::new());

    Effect::new(move |_| {
        let slug = course_slug.get();
        vscode_uri.set(format!(
            "vscode://vscode-remote/ssh-remote+lore-host/home/learner/projects/lore-labs/{slug}"
        ));
    });

    // 1. JS Challenge state
    let js_code = RwSignal::new("function add(a, b) {\n  return a + b;\n}".to_string());
    let js_result = RwSignal::new(None::<String>);

    // 2. Full interactive terminal state
    let term_input = RwSignal::new(String::new());
    let term_log = RwSignal::new(vec![
        "Lore sandbox ready (rootless bwrap · no network). Type `help` or tap a chip below."
            .to_string(),
    ]);
    let term_history = RwSignal::new(Vec::<String>::new());
    let history_idx = RwSignal::new(None::<usize>);
    let term_expanded = RwSignal::new(false);
    let term_mode = RwSignal::new("Ready".to_string());
    let term_busy = RwSignal::new(false);

    // 3. Pip Spyglass Inspector + File Review state
    let inspect_filename = RwSignal::new("main.rs".to_string());
    let inspect_code = RwSignal::new(sample_code_for_file("main.rs").to_string());
    let inspect_lines = RwSignal::new(
        sample_code_for_file("main.rs")
            .lines()
            .map(String::from)
            .collect::<Vec<_>>(),
    );
    let inspecting = RwSignal::new(false);
    let inspect_status = RwSignal::new("Ready to inspect".to_string());
    let review_result = RwSignal::new(None::<SubmissionReview>);

    // 4. Speaking drill & 5. Cyber lab state
    let lab_input = RwSignal::new(String::new());
    let lab_result = RwSignal::new(None::<(bool, String)>);

    let run_terminal_cmd = move |raw_cmd: String| {
        let cmd = raw_cmd.trim().to_string();
        if cmd.is_empty() {
            return;
        }
        term_input.set(String::new());
        history_idx.set(None);
        term_history.update(|h| {
            if h.last().map(String::as_str) != Some(cmd.as_str()) {
                h.push(cmd.clone());
            }
            if h.len() > 50 {
                h.remove(0);
            }
        });
        if cmd == "clear" {
            term_log.set(vec!["Terminal cleared.".to_string()]);
            return;
        }
        term_log.update(|lines| {
            lines.push(format!("lore@sandbox:~/lab$ {cmd}"));
        });
        term_busy.set(true);

        let slug = course_slug.get_untracked();
        let payload = serde_json::json!({
            "command": cmd,
            "session_id": slug,
            "timeout_secs": 5
        })
        .to_string();
        let cb = Closure::once(move |ok: bool, status: u16, body: String| {
            term_busy.set(false);
            if ok && let Ok(dto) = serde_json::from_str::<TerminalExecDto>(&body) {
                term_mode.set("Server bwrap".into());
                term_log.update(|lines| {
                    if !dto.stdout.trim_end().is_empty() {
                        lines.push(dto.stdout.trim_end().to_string());
                    }
                    if !dto.stderr.trim_end().is_empty() {
                        lines.push(format!("[stderr] {}", dto.stderr.trim_end()));
                    }
                    lines.push(format!("[exit {} · {}ms]", dto.exit_code, dto.duration_ms));
                    if lines.len() > 100 {
                        let drop = lines.len() - 100;
                        lines.drain(0..drop);
                    }
                });
            } else {
                term_mode.set("Disconnected".into());
                let err = extract_api_error(status, &body);
                term_log.update(|lines| {
                    lines.push(format!("[error] Terminal unreachable: {err}"));
                });
            }
        });
        let url = resolve_api_url("/api/terminal/exec");
        lore_fetch_json(&url, "POST", &payload, 10_000, &cb);
        cb.forget();
    };

    let on_term_keydown = move |ev: leptos::ev::KeyboardEvent| match ev.key().as_str() {
        "Enter" => {
            ev.prevent_default();
            run_terminal_cmd(term_input.get_untracked());
        }
        "ArrowUp" => {
            ev.prevent_default();
            let h = term_history.get_untracked();
            if h.is_empty() {
                return;
            }
            let next = match history_idx.get_untracked() {
                None => h.len() - 1,
                Some(i) => i.saturating_sub(1),
            };
            history_idx.set(Some(next));
            term_input.set(h[next].clone());
        }
        "ArrowDown" => {
            ev.prevent_default();
            let h = term_history.get_untracked();
            let Some(i) = history_idx.get_untracked() else {
                return;
            };
            if i + 1 < h.len() {
                history_idx.set(Some(i + 1));
                term_input.set(h[i + 1].clone());
            } else {
                history_idx.set(None);
                term_input.set(String::new());
            }
        }
        _ => {}
    };

    let start_pip_inspection = move |filename: String, preview: String, header: Vec<u8>| {
        let topic = catalog.get_untracked().active_course().title;
        inspect_filename.set(filename.clone());
        inspect_lines.set(preview.lines().take(6).map(String::from).collect());
        inspecting.set(true);
        inspect_status.set("Inspecting line by line...".into());

        let delay_ms = if lore_prefers_reduced_motion() {
            0
        } else {
            1400
        };
        let payload = serde_json::json!({
            "filename": filename,
            "topic": topic,
            "text_preview": preview,
            "header_hex": hex_encode_bytes(&header)
        })
        .to_string();

        let fn_local = filename.clone();
        let pv_local = preview.clone();
        let hd_local = header.clone();
        let tp_local = topic.clone();

        let cb = Closure::once(move |ok: bool, _status: u16, body: String| {
            let parsed = if ok {
                serde_json::from_str::<SubmissionReview>(&body).ok()
            } else {
                None
            };
            let final_rev = parsed.unwrap_or_else(|| {
                review_submission_locally(&fn_local, &pv_local, &hd_local, &tp_local)
            });
            let done_label = if final_rev.compiler_tool.is_some() {
                if final_rev.compiler_passed == Some(true) {
                    "Compiler + Pip OK".to_string()
                } else {
                    "Compiler error found".to_string()
                }
            } else {
                "Inspection complete".to_string()
            };
            let apply_cb: Closure<dyn FnMut()> = Closure::wrap(Box::new(move || {
                review_result.set(Some(final_rev.clone()));
                inspecting.set(false);
                inspect_status.set(done_label.clone());
            }));
            lore_schedule_timeout(delay_ms, &apply_cb);
            apply_cb.forget();
        });
        let url = resolve_api_url("/api/review/submission");
        lore_fetch_json(&url, "POST", &payload, 10_000, &cb);
        cb.forget();
    };

    let on_file_change = move |_| {
        let cb: Closure<dyn FnMut(String, String, Vec<u8>)> = Closure::wrap(Box::new(
            move |filename: String, preview: String, header: Vec<u8>| {
                inspect_code.set(preview.clone());
                start_pip_inspection(filename, preview, header);
            },
        ));
        lore_read_uploaded_file("lab-file-input", &cb);
        cb.forget();
    };

    let on_vscode_click = move |_| {
        let slug = course_slug.get_untracked();
        let title = catalog.get_untracked().active_course().title;
        let payload = serde_json::json!({
            "course_slug": slug,
            "language": title
        })
        .to_string();
        vscode_status.set("Preparing lore-host workspace...".into());
        let cb = Closure::once(move |ok: bool, _status: u16, body: String| {
            if ok && let Ok(ws) = serde_json::from_str::<WorkspaceDto>(&body) {
                vscode_uri.set(ws.vscode_ssh_uri);
                vscode_status.set(format!(
                    "Workspace ready at {} ({})",
                    ws.host_path,
                    ws.files.join(", ")
                ));
            } else {
                vscode_status
                    .set("Opening Remote-SSH link (connect lore-api to auto-seed files).".into());
            }
        });
        let url = resolve_api_url("/api/labs/workspace");
        lore_fetch_json(&url, "POST", &payload, 10_000, &cb);
        cb.forget();
    };

    view! {
        <div class="screen" data-testid="labs-page">
            <div class="sub-header">
                <a href="/study" class="sub-back" aria-label="Back to Study">
                    <Icon icon=icondata::LuChevronLeft />
                </a>
                <div class="sub-header-copy">
                    <h1 class="screen-title">"Labs"</h1>
                    <p class="screen-sub">"Full terminal, VS Code, compiler checks & Pip inspector"</p>
                </div>
            </div>

            // 1. Code sandbox challenge
            <section class="lab-card" data-testid="lab-code">
                <div class="lab-head">
                    <span class="study-tile-icon tint-teal"><Icon icon=icondata::LuCode /></span>
                    <div>
                        <p class="lab-title">"Write code (JS in-browser)"</p>
                        <p class="lab-sub">"Python runs via rootless bwrap (/api/sandbox/run)"</p>
                    </div>
                </div>
                <textarea
                    class="lab-editor"
                    rows="4"
                    autocapitalize="off"
                    spellcheck="false"
                    aria-label="JavaScript code editor"
                    prop:value=move || js_code.get()
                    on:input=move |ev| js_code.set(event_target_value(&ev))
                ></textarea>
                <button
                    type="button"
                    class="btn btn-teal"
                    data-testid="lab-run-js"
                    on:click=move |_| {
                        let cb = Closure::once(move |out: String| js_result.set(Some(out)));
                        lore_run_js_challenge(&js_code.get_untracked(), &cb);
                        cb.forget();
                    }
                >
                    "RUN TESTS"
                </button>
                {move || js_result.get().map(|res| view! {
                    <p class="screen-notice" data-testid="lab-js-result" role="status">{res}</p>
                })}
            </section>

            // 2. Full Interactive Practice Terminal + Open in VS Code
            <section
                class=move || {
                    if term_expanded.get() {
                        "lab-card lab-terminal-expanded"
                    } else {
                        "lab-card"
                    }
                }
                data-testid="lab-terminal-env"
            >
                <div class="lab-head">
                    <span class="study-tile-icon tint-amber"><Icon icon=icondata::LuTerminal /></span>
                    <div class="kit-copy">
                        <p class="lab-title">"Practice terminal"</p>
                        <p class="lab-sub">
                            {move || format!("lore-labs/{} · {}", course_slug.get(), term_mode.get())}
                        </p>
                    </div>
                    <span class=move || {
                        if term_mode.get() == "Server bwrap" {
                            "pill-badge pill-green"
                        } else {
                            "pill-badge pill-amber"
                        }
                    }>
                        {move || if term_busy.get() { "Running..." } else { "Sandbox" }}
                    </span>
                </div>

                <div class="lab-term-toolbar">
                    <a
                        class="btn btn-teal lab-vscode-btn"
                        data-testid="lab-open-vscode"
                        href=move || vscode_uri.get()
                        on:click=on_vscode_click
                    >
                        <Icon icon=icondata::LuCode />
                        "Open in VS Code"
                    </a>
                    <button
                        type="button"
                        class="btn btn-ghost lab-tool-btn"
                        data-testid="lab-copy-ssh"
                        on:click=move |_| {
                            let cmd = format!(
                                "ssh lore-host 'cd ~/projects/lore-labs/{} && ls'",
                                course_slug.get_untracked()
                            );
                            lore_copy_text(&cmd);
                            vscode_status.set(format!("Copied: {cmd}"));
                        }
                    >
                        "Copy SSH"
                    </button>
                    <button
                        type="button"
                        class="btn btn-ghost lab-tool-btn"
                        data-testid="lab-term-expand"
                        on:click=move |_| term_expanded.update(|v| *v = !*v)
                    >
                        {move || if term_expanded.get() { "Collapse" } else { "Expand" }}
                    </button>
                    <button
                        type="button"
                        class="btn btn-ghost lab-tool-btn"
                        data-testid="lab-term-clear"
                        on:click=move |_| term_log.set(vec!["Terminal cleared.".to_string()])
                    >
                        "Clear"
                    </button>
                </div>

                {move || {
                    let s = vscode_status.get();
                    (!s.is_empty()).then(|| view! {
                        <p class="kit-sub" role="status">{s}</p>
                    })
                }}

                <div class="lab-term-chips" aria-label="Quick terminal commands">
                    {["rustc --version", "g++ --version", "python3 --version", "ls -la", "cat main.rs"]
                        .into_iter()
                        .map(|cmd| {
                            view! {
                                <button
                                    type="button"
                                    class="chip lab-term-chip"
                                    on:click=move |_| run_terminal_cmd(cmd.to_string())
                                >
                                    {cmd}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>

                <div class="lab-terminal-full">
                    <pre class="lab-terminal-log" data-testid="lab-term-output">
                        {move || term_log.get().join("\n")}
                    </pre>
                    <div class="lab-mobile-keys" aria-label="Mobile coding keys">
                        {[
                            ("↑", "__up__"),
                            ("↓", "__dn__"),
                            ("Tab", "    "),
                            ("|", "|"),
                            ("&&", " && "),
                            ("{", "{"),
                            ("}", "}"),
                            (";", ";"),
                            ("\"", "\""),
                            ("'", "'"),
                        ]
                        .into_iter()
                        .map(|(label, val)| {
                            view! {
                                <button
                                    type="button"
                                    class="lab-mkey"
                                    on:click=move |_| {
                                        if val == "__up__" {
                                            let h = term_history.get_untracked();
                                            if !h.is_empty() {
                                                let next = match history_idx.get_untracked() {
                                                    None => h.len() - 1,
                                                    Some(i) => i.saturating_sub(1),
                                                };
                                                history_idx.set(Some(next));
                                                term_input.set(h[next].clone());
                                            }
                                        } else if val == "__dn__" {
                                            let h = term_history.get_untracked();
                                            if let Some(i) = history_idx.get_untracked() {
                                                if i + 1 < h.len() {
                                                    history_idx.set(Some(i + 1));
                                                    term_input.set(h[i + 1].clone());
                                                } else {
                                                    history_idx.set(None);
                                                    term_input.set(String::new());
                                                }
                                            }
                                        } else {
                                            term_input.update(|s| s.push_str(val));
                                        }
                                    }
                                >
                                    {label}
                                </button>
                            }
                        })
                        .collect_view()}
                    </div>
                    <div class="lab-term-prompt-row">
                        <span class="lab-term-prompt" aria-hidden="true">"lore$"</span>
                        <input
                            type="text"
                            class="lab-term-input"
                            data-testid="lab-term-input"
                            autocapitalize="off"
                            spellcheck="false"
                            placeholder="Type command (Enter to run)"
                            aria-label="Terminal command"
                            prop:value=move || term_input.get()
                            on:input=move |ev| term_input.set(event_target_value(&ev))
                            on:keydown=on_term_keydown
                        />
                        <button
                            type="button"
                            class="btn btn-amber lab-term-run-btn"
                            data-testid="lab-term-run"
                            on:click=move |_| run_terminal_cmd(term_input.get_untracked())
                        >
                            "RUN"
                        </button>
                    </div>
                </div>
            </section>

            // 3. Pip Spyglass Code Inspector & Upload Review
            <section class="lab-card" data-testid="lab-upload-review">
                <div class="lab-head">
                    <span class="study-tile-icon tint-teal"><Icon icon=icondata::LuUpload /></span>
                    <div>
                        <p class="lab-title">"Upload & inspect with Pip"</p>
                        <p class="lab-sub">"Real rustc, g++, gcc, python3 & node checks on lore-host"</p>
                    </div>
                </div>

                <PipCodeInspector
                    active=inspecting.read_only().into()
                    filename=inspect_filename.read_only().into()
                    lines=inspect_lines.read_only().into()
                    status_text=inspect_status.read_only().into()
                />

                <div class="lab-term-chips" aria-label="Sample file language">
                    {["main.rs", "main.cpp", "script.py"]
                        .into_iter()
                        .map(|fname| {
                            view! {
                                <button
                                    type="button"
                                    class=move || {
                                        if inspect_filename.get() == fname {
                                            "chip onboard-chip-active"
                                        } else {
                                            "chip"
                                        }
                                    }
                                    on:click=move |_| {
                                        let code = sample_code_for_file(fname).to_string();
                                        inspect_filename.set(fname.to_string());
                                        inspect_code.set(code.clone());
                                        inspect_lines.set(code.lines().take(6).map(String::from).collect());
                                    }
                                >
                                    {fname}
                                </button>
                            }
                        })
                        .collect_view()}
                </div>

                <textarea
                    class="lab-editor"
                    rows="5"
                    data-testid="lab-inspect-code"
                    aria-label="Code to inspect with Pip"
                    prop:value=move || inspect_code.get()
                    on:input=move |ev| {
                        let v = event_target_value(&ev);
                        inspect_lines.set(v.lines().take(6).map(String::from).collect());
                        inspect_code.set(v);
                    }
                ></textarea>

                <div class="provider-actions">
                    <button
                        type="button"
                        class="btn btn-amber"
                        data-testid="lab-inspect-run"
                        on:click=move |_| {
                            let fname = inspect_filename.get_untracked();
                            let code = inspect_code.get_untracked();
                            let header = code.bytes().take(16).collect::<Vec<u8>>();
                            start_pip_inspection(fname, code, header);
                        }
                    >
                        "INSPECT WITH PIP"
                    </button>
                    <button
                        type="button"
                        class="btn btn-ghost"
                        data-testid="lab-inspect-replay"
                        on:click=move |_| {
                            let fname = inspect_filename.get_untracked();
                            let code = inspect_code.get_untracked();
                            let header = code.bytes().take(16).collect::<Vec<u8>>();
                            start_pip_inspection(fname, code, header);
                        }
                    >
                        "REPLAY SCAN"
                    </button>
                </div>

                <input
                    id="lab-file-input"
                    type="file"
                    class="lab-file-input"
                    data-testid="lab-file-input"
                    aria-label="Choose a file to review"
                    accept=".rs,.cpp,.c,.h,.py,.js,.ts,.pcap,.pcapng,.stl,.obj,.step,.kicad_pcb,.gd,.tscn,.cs,.glb,.gltf,.json,.toml,.yaml,.csv,.md,.txt,.pdf,.mid,.musicxml"
                    on:change=on_file_change
                />

                {move || review_result.get().map(|rev| view! {
                    <div class="review-card" data-testid="lab-review-result">
                        <div class="me-goal-head">
                            <span class="lab-title">{rev.filename}</span>
                            <span class=if rev.passed { "pill-badge pill-green" } else { "pill-badge pill-amber" }>
                                {format!("{}%", rev.score_pct)}
                            </span>
                        </div>
                        <p class="kit-sub">
                            {format!("{} · Inspector: {}", rev.detected_format, rev.inspector_tool)}
                        </p>
                        <div class="lab-term-chips">
                            <span class=if rev.vetted_plugin { "pill-badge pill-green" } else { "pill-badge pill-amber" }>
                                {if rev.vetted_plugin { "Vetted plugin" } else { "Needs owner approval" }}
                            </span>
                            {rev.compiler_tool.map(|tool| {
                                let ok = rev.compiler_passed == Some(true);
                                view! {
                                    <span class=if ok { "pill-badge pill-green" } else { "pill-badge pill-amber" }>
                                        {if ok { format!("{tool}: PASS") } else { format!("{tool}: ERROR") }}
                                    </span>
                                }
                            })}
                        </div>
                        {rev.compiler_output.filter(|d| !d.trim().is_empty()).map(|diag| view! {
                            <pre class="lab-compiler-diag">{diag}</pre>
                        })}
                        {(!rev.strengths.is_empty()).then(|| view! {
                            <ul class="review-list">
                                {rev.strengths.into_iter().map(|s| view! { <li>{s}</li> }).collect_view()}
                            </ul>
                        })}
                        <p class="onboard-label">"BEST-PRACTICE NOTES"</p>
                        <ul class="review-list">
                            {rev.best_practice_notes.into_iter().map(|n| view! { <li>{n}</li> }).collect_view()}
                        </ul>
                    </div>
                })}
            </section>

            // 4. Speaking drill
            <section class="lab-card" data-testid="lab-speech">
                <div class="lab-head">
                    <span class="study-tile-icon tint-purple"><Icon icon=icondata::LuMic /></span>
                    <div>
                        <p class="lab-title">"Speaking drill"</p>
                        <p class="lab-sub">"Listen, then record a phrase of your choice."</p>
                    </div>
                </div>
                <div class="voice-tools" data-mode="lab" data-text="こんにちは" data-course="Japanese"></div>
            </section>

            // 5. Cyber lab terminal task
            <section class="lab-card" data-testid="lab-cyber">
                <div class="lab-head">
                    <span class="study-tile-icon tint-orange"><Icon icon=icondata::LuTerminal /></span>
                    <div>
                        <p class="lab-title">"Cyber lab: Wireshark HTTP filter"</p>
                        <p class="lab-sub">"Local disposable target only — never external hosts"</p>
                    </div>
                </div>
                <div class="lab-terminal" aria-label="Lab terminal">
                    "$ tshark -r sample-http.pcap -Y \"<your filter>\""
                </div>
                <input
                    type="text"
                    class="ta-input"
                    placeholder="Enter display filter (e.g. tcp.port == 80)"
                    aria-label="Display filter"
                    data-testid="lab-cyber-input"
                    prop:value=move || lab_input.get()
                    on:input=move |ev| lab_input.set(event_target_value(&ev))
                />
                <button
                    type="button"
                    class="btn btn-teal"
                    data-testid="lab-cyber-check"
                    on:click=move |_| {
                        let norm = lab_input.get_untracked().trim().to_lowercase().replace(' ', "");
                        let ok = norm == "tcp.port==80";
                        lab_result.set(Some((
                            ok,
                            if ok {
                                "PASS: Matched TCP port 80 packets.".into()
                            } else {
                                "Try again: filter TCP port 80 with tcp.port == 80.".into()
                            },
                        )));
                    }
                >
                    "VERIFY END-STATE"
                </button>
                {move || lab_result.get().map(|(ok, msg)| view! {
                    <p
                        class=if ok { "screen-notice" } else { "lab-fail-note" }
                        data-testid="lab-cyber-result"
                        role="status"
                    >
                        {msg}
                    </p>
                })}
            </section>
        </div>
    }
}
