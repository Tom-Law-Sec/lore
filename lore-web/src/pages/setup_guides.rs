//! Per-provider, per-OS setup guides shown in first-run onboarding: the exact commands
//! a learner runs to start a local engine or to obtain an API key. Static data only.

use leptos::prelude::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen(inline_js = "
export function lore_guess_os() {
    try {
        const ua = (navigator.userAgent || '').toLowerCase();
        if (ua.includes('win')) return 'windows';
        if (ua.includes('mac')) return 'macos';
    } catch (_) {}
    return 'linux';
}
export function lore_copy_text(t) {
    try { navigator.clipboard.writeText(t); } catch (_) {}
}
")]
extern "C" {
    fn lore_guess_os() -> String;
    fn lore_copy_text(t: &str);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Windows,
    Mac,
    Linux,
}

impl Os {
    pub const ALL: [Os; 3] = [Os::Windows, Os::Mac, Os::Linux];

    pub fn label(self) -> &'static str {
        match self {
            Os::Windows => "Windows",
            Os::Mac => "macOS",
            Os::Linux => "Linux",
        }
    }

    fn from_guess(s: &str) -> Os {
        match s {
            "windows" => Os::Windows,
            "macos" => Os::Mac,
            _ => Os::Linux,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GuideStep {
    pub title: &'static str,
    pub body: &'static str,
    pub command: Option<String>,
}

fn step(title: &'static str, body: &'static str, command: Option<&str>) -> GuideStep {
    GuideStep {
        title,
        body,
        command: command.map(str::to_string),
    }
}

fn env_cmd(os: Os, name: &str) -> String {
    match os {
        Os::Windows => format!("setx {name} \"PASTE_KEY_HERE\""),
        _ => format!("export {name}=\"PASTE_KEY_HERE\""),
    }
}

/// Steps for `provider_id` (`AiProviderKind::id()`) on `os`. Always non-empty.
pub fn guides(provider_id: &str, os: Os) -> Vec<GuideStep> {
    match provider_id {
        "local_llama" => {
            let (llama, ollama, install) = match os {
                Os::Windows => (
                    "llama-server.exe -m C:\\models\\model.gguf --host 127.0.0.1 --port 8080 --api-key MYKEY",
                    "ollama serve",
                    "winget install ggml.llamacpp   # or: winget install Ollama.Ollama",
                ),
                Os::Mac => (
                    "llama-server -m ~/models/model.gguf --host 127.0.0.1 --port 8080 --api-key MYKEY",
                    "ollama serve",
                    "brew install llama.cpp   # or: brew install ollama",
                ),
                Os::Linux => (
                    "./llama-server -m ~/models/model.gguf --host 127.0.0.1 --port 8080 --api-key MYKEY",
                    "ollama serve",
                    "# Download from https://ollama.com or https://github.com/ggml-org/llama.cpp/releases",
                ),
            };
            vec![
                step(
                    "1. Install an engine",
                    "Any OpenAI-compatible server works: Strata, llama.cpp, Ollama, LM Studio, vLLM, llama-swap, KoboldCpp, TabbyAPI.",
                    Some(install),
                ),
                step(
                    "Connect an existing Strata server",
                    "Use the Strata URL as seen by the Lore server, e.g. http://127.0.0.1:18881/v1. Use /v1/chat/completions and the exact model ID from /v1/models. Leave the key blank only for an engine that allows it. An agent exposing this protocol works here too.",
                    None,
                ),
                step(
                    "2a. llama.cpp",
                    "Endpoint URL: http://127.0.0.1:8080/v1. The API key is whatever you passed to --api-key (omit the flag for none).",
                    Some(llama),
                ),
                step(
                    "2b. Ollama",
                    "Endpoint URL: http://127.0.0.1:11434/v1. No key needed. Pull a model first.",
                    Some(&format!("{ollama}\nollama pull qwen3")),
                ),
                step(
                    "2c. LM Studio",
                    "Endpoint URL: http://127.0.0.1:1234/v1. Load a model in LM Studio, then start the local server.",
                    Some("lms server start"),
                ),
                step(
                    "2d. vLLM",
                    "Endpoint URL: http://127.0.0.1:8000/v1.",
                    Some("vllm serve Qwen/Qwen3-8B --api-key MYKEY"),
                ),
                step(
                    "3. Connect",
                    "Paste the endpoint URL and key above, press DETECT MODELS to fill the model name, then TEST CONNECTION. A 401 means the engine needs the key.",
                    None,
                ),
            ]
        }
        "claude" => vec![
            step(
                "Claude API · separate billing",
                "Use Claude · Manual handoff under Subscription accounts to work with your Claude plan. For direct API access open console.anthropic.com, go to API keys, create a key and copy it.",
                None,
            ),
            step(
                "2. Optional: keep it in your shell",
                "Lore stores the key on the server you run it on. Paste it into the field above.",
                Some(&env_cmd(os, "ANTHROPIC_API_KEY")),
            ),
        ],
        "chatgpt" => vec![
            step(
                "OpenAI API · separate billing",
                "Use ChatGPT under Subscription accounts to sign in with your plan. For direct API access open platform.openai.com/api-keys, create a secret key and copy it.",
                None,
            ),
            step(
                "2. Optional: keep it in your shell",
                "Paste the key into the field above.",
                Some(&env_cmd(os, "OPENAI_API_KEY")),
            ),
        ],
        "gemini" => vec![
            step(
                "1. Create a key",
                "Open aistudio.google.com/apikey, create a key and copy it.",
                None,
            ),
            step(
                "2. Optional: keep it in your shell",
                "Paste the key into the field above.",
                Some(&env_cmd(os, "GEMINI_API_KEY")),
            ),
        ],
        _ => vec![
            step(
                "1. Use your Google account",
                "Open Subscription accounts above and select Antigravity. Complete Google sign-in and return the one-time authorization code there.",
                None,
            ),
            step(
                "2. Connect",
                "Choose Use as lead and save the teaching team. Leave these individual endpoint fields alone unless you run a separate gateway.",
                None,
            ),
        ],
    }
}

/// OS picker plus the copy-able steps for the chosen provider.
#[component]
pub fn SetupGuide(provider_id: Signal<String>) -> impl IntoView {
    let os = RwSignal::new(Os::from_guess(&lore_guess_os()));
    view! {
        <div class="onboard-group" data-testid="setup-guide">
            <span class="onboard-label">"YOUR COMPUTER'S OPERATING SYSTEM"</span>
            <div class="chip-row">
                {Os::ALL
                    .into_iter()
                    .map(|o| {
                        view! {
                            <button
                                type="button"
                                class=move || if os.get() == o { "chip onboard-chip-active" } else { "chip" }
                                on:click=move |_| os.set(o)
                            >
                                {o.label()}
                            </button>
                        }
                    })
                    .collect_view()}
            </div>
            {move || {
                guides(&provider_id.get(), os.get())
                    .into_iter()
                    .map(|g| {
                        let cmd = g.command.clone();
                        view! {
                            <div class="onboard-guide-step">
                                <strong>{g.title}</strong>
                                <p class="onboard-note">{g.body}</p>
                                {cmd.map(|c| {
                                    let copy = c.clone();
                                    view! {
                                        <pre class="lab-compiler-diag">{c}</pre>
                                        <button
                                            type="button"
                                            class="btn btn-ghost"
                                            on:click=move |_| lore_copy_text(&copy)
                                        >
                                            "COPY"
                                        </button>
                                    }
                                })}
                            </div>
                        }
                    })
                    .collect_view()
            }}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_provider_and_os_has_steps() {
        for p in ["local_llama", "claude", "chatgpt", "gemini", "antigravity"] {
            for os in Os::ALL {
                assert!(!guides(p, os).is_empty(), "{p} {os:?}");
            }
        }
    }
}
