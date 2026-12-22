//! AI provider configuration types and free-form goal refinement (`lore-core`).
//!
//! Supports connecting:
//! - `LocalLlama`: any self-hosted OpenAI-compatible engine (llama.cpp, llama-swap,
//!   Ollama, LM Studio, vLLM, TabbyAPI, KoboldCpp, text-generation-webui, …)
//! - `Claude`: Anthropic Messages API (or compatible proxy)
//! - `ChatGpt`: OpenAI Chat Completions API (or compatible proxy)
//! - `Gemini`: Google Generative Language API (or compatible proxy)
//! - `Antigravity`: local or remote Antigravity/OpenAI-compatible gateway
//!
//! Security invariant: `AiProviderPublicConfig` and `AiProviderSettings` NEVER
//! store raw API keys or tokens — only `key_configured` and a masked `key_hint`.

use serde::{Deserialize, Serialize};

/// Universal instruction sent to EVERY AI provider (local OpenAI-compatible engine,
/// Claude, ChatGPT, Gemini, Antigravity) whenever generating language content.
pub const PRONUNCIATION_SYSTEM_RULE: &str = "PRONUNCIATION RULE (all languages & providers): When teaching any spoken language where the learner may not yet know the target script or exact pronunciation (for example: Japanese -> romaji, Mandarin -> pinyin, Korean -> Revised Romanisation, Arabic/Hebrew/Cyrillic/Greek/Hindi -> readable phonetic transliteration in the learner's script, or English taught to an Arabic/French/other native speaker -> phonetic spelling in the learner's script/phonetics), ALWAYS provide a `pronunciation` field showing how the word or phrase sounds spoken aloud. NEVER put the translated meaning in `pronunciation`. If the course is not a language (e.g. C++, Rust, networking) or phonetic reading does not apply, omit `pronunciation` (null).";

/// Practical lab + file-format reader rule applied across all AI providers.
pub const PRACTICAL_AND_FILE_FORMATS_RULE: &str = "PRACTICAL LAB & FILE FORMAT RULE: Adapt session depth to the learner's chosen Daily or Weekly schedule (e.g. 90-180 min weekly sessions split into theory + hands-on practical build lab). For programming, cyber, engineering, or creative courses, include real build/terminal tasks and grade uploaded work for correctness and best practices. List required file-format reader plugins up front using the vetted registry (.rs/.cpp/.py/.js/.pcap/.stl/.obj/.step/.gd/.pdf/.mid); never install unvetted reader plugins without explicit owner approval.";

/// Timestamped video-snippet rule applied across all AI providers.
pub const VIDEO_SNIPPET_RULE: &str = "VIDEO SNIPPET RULE: When recommending free tutorial videos (e.g. YouTube/NewPipe/Piped), cite exact `[start_secs, end_secs]` clip windows and concise bullet notes for ONLY the relevant segment — never ask learners to watch an entire multi-hour video.";

/// Anti-cheating Socratic tutor + dynamic animated diagram rule applied across all AI providers.
pub const TUTOR_NO_CHEATING_AND_DIAGRAMS_RULE: &str = "SOCRATIC TUTOR & DYNAMIC DIAGRAMS RULE: When acting as Pip the tutor, NEVER give the direct answer to an active quiz, exercise, test, or coding/lab task, and NEVER complete work for the learner. If asked for the answer or a shortcut, politely refuse and explain that Pip only guides understanding based on what the learner has studied so far. When a visual genuinely clarifies the concept (or the learner explicitly asks for one), dynamically emit a JSON `diagram` matching Lore's schema (`kind`: `function_graph` with `graph_spec.curve` in `quadratic`/`sine`/`linear`/`exponential`/`points`; `force_vector` with optional 2D `vectors: [{label, angle_deg, magnitude, color}]`; `energy_balance` with optional `bars: [{label, value_pct, color}]`; or `concept_flow` with 2-6 `nodes: [{label, detail}]`), plus 3 concise `steps`. When a visual is NOT helpful (e.g. a brief acknowledgement or simple definition), set `diagram` to `null`.";

/// Mandatory teach-before-quiz pedagogy rule applied across all AI providers & `lore-gen`.
pub const TEACH_BEFORE_QUIZ_RULE: &str = "TEACH-FIRST LESSON RULE: NEVER drop a beginner straight into quiz questions on an unfamiliar topic. Every lesson MUST follow 3 stages: (1) Teach Cards — concise explanation (<50 words each), concrete worked example, key bullet points, and a relevant timestamped video clip when helpful; (2) Theory Retrieval Questions — testing ONLY concepts introduced in Stage 1; (3) Practical Task — a small hands-on build/filter/application task inspected with feedback.";

/// Combined system instruction shared by all local and cloud AI providers.
pub fn combined_ai_system_rules() -> String {
    format!(
        "{TEACH_BEFORE_QUIZ_RULE}\n\n{PRONUNCIATION_SYSTEM_RULE}\n\n{PRACTICAL_AND_FILE_FORMATS_RULE}\n\n{VIDEO_SNIPPET_RULE}\n\n{TUTOR_NO_CHEATING_AND_DIAGRAMS_RULE}"
    )
}

/// Supported AI backends for goal refinement, tutoring, and course generation.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum AiProviderKind {
    /// Any local OpenAI-compatible engine (llama.cpp, llama-swap, Ollama, LM Studio,
    /// vLLM, TabbyAPI, KoboldCpp, text-generation-webui, …). The serde/id string
    /// stays `"local_llama"` for backwards compatibility with saved settings.
    LocalLlama,
    Claude,
    #[serde(rename = "chatgpt")]
    ChatGpt,
    Gemini,
    Antigravity,
}

impl AiProviderKind {
    /// All supported providers in display order.
    pub fn all() -> [AiProviderKind; 5] {
        [
            AiProviderKind::LocalLlama,
            AiProviderKind::Claude,
            AiProviderKind::ChatGpt,
            AiProviderKind::Gemini,
            AiProviderKind::Antigravity,
        ]
    }

    /// Stable snake_case identifier used in API paths, JSON, and DOM testids.
    pub fn id(self) -> &'static str {
        match self {
            AiProviderKind::LocalLlama => "local_llama",
            AiProviderKind::Claude => "claude",
            AiProviderKind::ChatGpt => "chatgpt",
            AiProviderKind::Gemini => "gemini",
            AiProviderKind::Antigravity => "antigravity",
        }
    }

    /// Human-readable display label.
    pub fn label(self) -> &'static str {
        match self {
            AiProviderKind::LocalLlama => "Local",
            AiProviderKind::Claude => "Claude",
            AiProviderKind::ChatGpt => "ChatGPT",
            AiProviderKind::Gemini => "Gemini",
            AiProviderKind::Antigravity => "Antigravity",
        }
    }

    /// Short description shown in the provider settings UI.
    pub fn tagline(self) -> &'static str {
        match self {
            AiProviderKind::LocalLlama => {
                "Strata, Ollama, llama.cpp, vLLM, LM Studio or an OpenAI-compatible agent"
            }
            AiProviderKind::Claude => {
                "Anthropic API · use the teaching team for manual Claude reviews"
            }
            AiProviderKind::ChatGpt => "OpenAI API · use the teaching team for ChatGPT via Codex",
            AiProviderKind::Gemini => "Google AI API or compatible proxy · fast multimodal",
            AiProviderKind::Antigravity => {
                "OpenAI-compatible gateway · use the teaching team for Antigravity CLI"
            }
        }
    }

    /// Default endpoint URL for this provider.
    pub fn default_base_url(self) -> &'static str {
        match self {
            AiProviderKind::LocalLlama => "http://127.0.0.1:8780/v1",
            AiProviderKind::Claude => "https://api.anthropic.com",
            AiProviderKind::ChatGpt => "https://api.openai.com/v1",
            AiProviderKind::Gemini => "https://generativelanguage.googleapis.com",
            AiProviderKind::Antigravity => "http://127.0.0.1:8090/v1",
        }
    }

    /// Default model identifier for this provider. Empty string for the local
    /// OpenAI-compatible engine means "auto": pick the first model the engine
    /// reports from `GET /models` at call time.
    pub fn default_model(self) -> &'static str {
        match self {
            AiProviderKind::LocalLlama => "",
            AiProviderKind::Claude => "claude-sonnet-5-6",
            AiProviderKind::ChatGpt => "gpt-6-luna",
            AiProviderKind::Gemini => "gemini-3.8-flash",
            AiProviderKind::Antigravity => "gemini-2.5-pro",
        }
    }

    /// Earlier Lore defaults that the vendor has retired or scheduled to shut down.
    /// Saving any setting stored them, so most installs hold one nobody chose.
    /// Sources (checked 2026-12-22): Anthropic, OpenAI and Gemini deprecation pages.
    fn retired_default(self) -> Option<&'static str> {
        match self {
            AiProviderKind::Claude => Some("claude-sonnet-4-5"), // retired 2026-11-30
            AiProviderKind::ChatGpt => Some("gpt-4.1"),          // shuts down 2027-01-14
            AiProviderKind::Gemini => Some("gemini-2.5-pro"),    // rerouted 2026-12-01
            _ => None,
        }
    }

    /// Default chat endpoint path (or empty string when computed dynamically, e.g. Gemini).
    pub fn default_endpoint_path(self) -> &'static str {
        match self {
            AiProviderKind::LocalLlama | AiProviderKind::ChatGpt | AiProviderKind::Antigravity => {
                "/v1/chat/completions"
            }
            AiProviderKind::Claude => "/v1/messages",
            AiProviderKind::Gemini => "",
        }
    }

    /// Whether the default official endpoint requires an API key/token.
    pub fn requires_key(self) -> bool {
        !matches!(self, AiProviderKind::LocalLlama)
    }
}

/// Public (secret-free) configuration for a single AI provider.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AiProviderPublicConfig {
    pub kind: AiProviderKind,
    pub base_url: String,
    #[serde(default)]
    pub endpoint_path: String,
    pub model: String,
    pub key_configured: bool,
    pub key_hint: Option<String>,
}

impl AiProviderPublicConfig {
    pub fn default_for(kind: AiProviderKind) -> Self {
        Self {
            kind,
            base_url: kind.default_base_url().to_string(),
            endpoint_path: kind.default_endpoint_path().to_string(),
            model: kind.default_model().to_string(),
            key_configured: false,
            key_hint: None,
        }
    }
}

/// Complete non-secret AI provider settings shared across `lore-api` and `lore-web`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AiProviderSettings {
    pub active: AiProviderKind,
    pub providers: Vec<AiProviderPublicConfig>,
}

impl Default for AiProviderSettings {
    fn default() -> Self {
        Self {
            active: AiProviderKind::LocalLlama,
            providers: AiProviderKind::all()
                .into_iter()
                .map(AiProviderPublicConfig::default_for)
                .collect(),
        }
    }
}

impl AiProviderSettings {
    /// Ensure all 5 provider entries exist (useful when loading older saved JSON).
    pub fn normalize(&mut self) {
        for kind in AiProviderKind::all() {
            if !self.providers.iter().any(|p| p.kind == kind) {
                self.providers
                    .push(AiProviderPublicConfig::default_for(kind));
            }
        }
        self.providers.sort_by_key(|p| {
            AiProviderKind::all()
                .iter()
                .position(|k| *k == p.kind)
                .unwrap_or(99)
        });
        for p in &mut self.providers {
            if p.endpoint_path.trim().is_empty() {
                p.endpoint_path = p.kind.default_endpoint_path().to_string();
            }
            // A proxy may still serve the old name, so only the vendor's own endpoint moves.
            if p.base_url == p.kind.default_base_url()
                && p.kind.retired_default() == Some(p.model.as_str())
            {
                p.model = p.kind.default_model().to_string();
            }
        }
    }

    pub fn get(&self, kind: AiProviderKind) -> Option<&AiProviderPublicConfig> {
        self.providers.iter().find(|p| p.kind == kind)
    }

    pub fn get_mut(&mut self, kind: AiProviderKind) -> &mut AiProviderPublicConfig {
        self.normalize();
        self.providers
            .iter_mut()
            .find(|p| p.kind == kind)
            .expect("normalized providers always contain all 5 kinds")
    }

    pub fn active_config(&self) -> AiProviderPublicConfig {
        self.get(self.active)
            .cloned()
            .unwrap_or_else(|| AiProviderPublicConfig::default_for(self.active))
    }
}

/// Mask a secret key/token so raw values never leave the server or enter browser storage.
pub fn mask_secret(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4 {
        Some("••••".to_string())
    } else {
        let tail: String = chars[chars.len() - 4..].iter().collect();
        Some(format!("••••{tail}"))
    }
}

/// Convert any free-form topic into a stable URL-safe course slug.
pub fn slugify_topic(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in raw.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    let trimmed = out.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "custom-course".to_string()
    } else if trimmed.len() > 64 {
        trimmed[..64].trim_end_matches('-').to_string()
    } else {
        trimmed
    }
}

/// Request payload for refining any user-typed learning goal.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GoalRefineRequest {
    pub raw_topic: String,
    pub reason: String,
    pub daily_goal: String,
    #[serde(default)]
    pub refinement_notes: Vec<String>,
}

/// Refined course scope returned by an AI provider or the deterministic local refiner.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct GoalRefinement {
    pub course_slug: String,
    pub refined_title: String,
    pub summary: String,
    pub clarifying_question: String,
    pub focus_chips: Vec<String>,
    pub suggested_sources: Vec<String>,
    pub diagnostic_question: String,
    pub diagnostic_options: Vec<String>,
    #[serde(default)]
    pub diagnostic_correct: Option<usize>,
    pub provider_used: String,
}

fn title_case_topic(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "Custom topic".to_string();
    }
    let mut chars = trimmed.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => "Custom topic".to_string(),
    }
}

/// Deterministic, offline-safe goal refiner that preserves ANY free-form topic
/// and incorporates every refinement note the learner adds.
pub fn refine_goal_locally(req: &GoalRefineRequest) -> GoalRefinement {
    let base_topic = title_case_topic(&req.raw_topic);
    let lower = req.raw_topic.to_lowercase();
    let slug = slugify_topic(&req.raw_topic);
    let notes: Vec<String> = req
        .refinement_notes
        .iter()
        .map(|n| n.trim().to_string())
        .filter(|n| !n.is_empty())
        .collect();

    let (domain_desc, clarifying_question, focus_chips, suggested_sources, diag_q, diag_opts) =
        if lower.contains("rust")
            || lower.contains("python")
            || lower.contains("javascript")
            || lower.contains("typescript")
            || lower.contains("coding")
            || lower.contains("programming")
            || lower.contains("kubernetes")
            || lower.contains("sql")
            || lower.contains("linux")
            || lower.contains("git")
        {
            (
                "project-based exercises with runnable checks and code-reading drills",
                "Should we lean more toward hands-on projects, debugging real bugs, or core mental models first?",
                vec![
                    "Hands-on mini projects",
                    "Mental models & internals",
                    "Debugging & edge cases",
                    "Interview prep",
                ],
                vec![
                    "Official docs",
                    "DevDocs",
                    "Exercism",
                    "MDN / language book",
                ],
                format!("Which approach best describes your current comfort with {base_topic}?"),
                vec![
                    "Never written or configured it before",
                    "Followed tutorials, want real fluency",
                    "Use it sometimes, want deeper mastery",
                ],
            )
        } else if lower.contains("japanese")
            || lower.contains("spanish")
            || lower.contains("french")
            || lower.contains("german")
            || lower.contains("korean")
            || lower.contains("chinese")
            || lower.contains("mandarin")
            || lower.contains("italian")
            || lower.contains("arabic")
        {
            (
                "CEFR-aligned reading, listening, speaking, and practical phrase drills",
                "Do you want to prioritise everyday conversation, reading/script, or travel phrases first?",
                vec![
                    "Everyday speaking",
                    "Reading & writing script",
                    "Travel survival phrases",
                    "Grammar & particles",
                ],
                vec![
                    "Tatoeba",
                    "kaikki.org Wiktionary",
                    "JMdict / official lexicons",
                ],
                format!("How familiar are you with basic phrases or script in {base_topic}?"),
                vec![
                    "Brand new — starting from zero",
                    "Know greetings and a few words",
                    "Can hold very short basic exchanges",
                ],
            )
        } else if lower.contains("wireshark")
            || lower.contains("nmap")
            || lower.contains("active directory")
            || lower.contains("cyber")
            || lower.contains("security")
            || lower.contains("pentest")
            || lower.contains("network")
            || lower.contains("packet")
            || lower.contains("ctf")
        {
            (
                "NICE-aligned concepts paired with safe disposable labs and terminal checks",
                "Are you aiming for blue-team analysis, red-team labs, or a certification exam?",
                vec![
                    "Hands-on lab workflows",
                    "Defence & detection",
                    "Exam prep",
                    "Reading real logs & pcaps",
                ],
                vec![
                    "MITRE ATT&CK",
                    "OWASP Cheat Sheets",
                    "Official vendor docs",
                    "CWE",
                ],
                format!("Which best matches your current experience with {base_topic}?"),
                vec![
                    "New to the tooling and protocols",
                    "Know the concepts, want lab practice",
                    "Comfortable in CLI, ready for harder scenarios",
                ],
            )
        } else if lower.contains("music")
            || lower.contains("piano")
            || lower.contains("guitar")
            || lower.contains("chord")
            || lower.contains("jazz")
            || lower.contains("singing")
            || lower.contains("harmony")
        {
            (
                "ear training, pattern recognition, and bite-sized theory applied to real songs",
                "Do you want to focus on reading notation, playing by ear, or writing/improvising?",
                vec![
                    "Playing by ear",
                    "Chords & progressions",
                    "Reading notation",
                    "Improvisation & songwriting",
                ],
                vec!["Open Music Theory", "MIT OCW", "Wikipedia (music theory)"],
                format!("Where are you starting from with {base_topic}?"),
                vec![
                    "Complete beginner",
                    "Know basic chords or scales",
                    "Play regularly, want tighter theory",
                ],
            )
        } else if lower.contains("sourdough")
            || lower.contains("baking")
            || lower.contains("bread")
            || lower.contains("cooking")
            || lower.contains("coffee")
            || lower.contains("espresso")
            || lower.contains("ferment")
            || lower.contains("culinary")
        {
            (
                "step-by-step technique cards, troubleshooting drills, and real-world ratios",
                "Should Pip focus on troubleshooting mistakes, core ratios/science, or a repeatable weekend routine?",
                vec![
                    "Troubleshooting mistakes",
                    "Science & ratios",
                    "Beginner equipment setup",
                    "Repeatable weekly routine",
                ],
                vec![
                    "Open textbooks",
                    "Wikipedia (food science)",
                    "Verified culinary references",
                ],
                format!("What is your current hands-on experience with {base_topic}?"),
                vec![
                    "Never tried it yet",
                    "Tried once or twice with mixed results",
                    "Make it regularly, want consistent quality",
                ],
            )
        } else if lower.contains("math")
            || lower.contains("calculus")
            || lower.contains("algebra")
            || lower.contains("physics")
            || lower.contains("chemistry")
            || lower.contains("biology")
            || lower.contains("stat")
            || lower.contains("history")
        {
            (
                "worked examples fading into practice problems with cited explanations",
                "Should we build intuition first with visual analogies, or jump straight into worked problems?",
                vec![
                    "Visual intuition first",
                    "Worked examples & drills",
                    "Exam-style questions",
                    "Real-world applications",
                ],
                vec!["OpenStax", "LibreTexts", "MIT OCW", "arXiv / Wikipedia"],
                format!("How comfortable are you with the fundamentals of {base_topic}?"),
                vec![
                    "Starting fresh from core definitions",
                    "Remember some basics, rusty on practice",
                    "Ready for applied problems and synthesis",
                ],
            )
        } else {
            (
                "retrieval-first 5-minute lessons, worked examples, and spaced review cards",
                "What outcome matters most so Pip can tailor the units tightly to you?",
                vec![
                    "Core fundamentals first",
                    "Practical real-world use",
                    "Common pitfalls to avoid",
                    "Step-by-step capstone project",
                ],
                vec![
                    "Wikipedia / Wikidata",
                    "OpenStax",
                    "OpenAlex",
                    "Curated domain allowlist",
                ],
                format!("How familiar are you with {base_topic} right now?"),
                vec![
                    "Brand new — build from the ground up",
                    "Know key terms, want structured practice",
                    "Comfortable with basics — challenge me higher",
                ],
            )
        };

    let reason = if req.reason.trim().is_empty() {
        "personal mastery"
    } else {
        req.reason.trim()
    };
    let daily = if req.daily_goal.trim().is_empty() {
        "10 min"
    } else {
        req.daily_goal.trim()
    };

    let refined_title = if notes.is_empty() {
        base_topic.clone()
    } else {
        format!("{base_topic} — {}", notes.last().unwrap())
    };

    let summary = if notes.is_empty() {
        format!("Custom course for {base_topic} ({reason}, {daily}/day): {domain_desc}.")
    } else {
        format!(
            "Custom course for {base_topic} ({reason}, {daily}/day), tailored to: {}. Built with {domain_desc}.",
            notes.join(" · ")
        )
    };

    GoalRefinement {
        course_slug: slug,
        refined_title,
        summary,
        clarifying_question: clarifying_question.to_string(),
        focus_chips: focus_chips.into_iter().map(str::to_string).collect(),
        suggested_sources: suggested_sources.into_iter().map(str::to_string).collect(),
        diagnostic_question: diag_q,
        diagnostic_correct: None,
        diagnostic_options: diag_opts.into_iter().map(str::to_string).collect(),
        provider_used: "Local refiner (preview)".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_settings_include_all_five_providers() {
        let s = AiProviderSettings::default();
        assert_eq!(s.active, AiProviderKind::LocalLlama);
        assert_eq!(s.providers.len(), 5);
        for kind in AiProviderKind::all() {
            let p = s.get(kind).expect("provider present");
            assert!(!p.base_url.is_empty());
            // Local engine defaults to "" (auto-detect first model); cloud providers ship a model.
            if kind == AiProviderKind::LocalLlama {
                assert!(p.model.is_empty());
            } else {
                assert!(!p.model.is_empty());
            }
            assert!(!p.key_configured);
            assert!(p.key_hint.is_none());
        }
    }

    #[test]
    fn local_provider_label_is_generic_and_id_stays_local_llama() {
        assert_eq!(AiProviderKind::LocalLlama.label(), "Local");
        assert_eq!(AiProviderKind::LocalLlama.id(), "local_llama");
        assert_eq!(
            serde_json::to_string(&AiProviderKind::LocalLlama).unwrap(),
            "\"local_llama\""
        );
    }

    #[test]
    fn old_saved_settings_json_with_local_llama_still_deserializes() {
        // Exact shape written by older Lore versions (hard-coded llama-server defaults, no endpoint_path).
        let legacy = r#"{
            "active": "local_llama",
            "providers": [
                {
                    "kind": "local_llama",
                    "base_url": "http://127.0.0.1:8780/v1",
                    "model": "qwen-4-35b-a3b",
                    "key_configured": false,
                    "key_hint": null
                }
            ]
        }"#;
        let mut s: AiProviderSettings = serde_json::from_str(legacy).unwrap();
        assert_eq!(s.active, AiProviderKind::LocalLlama);
        let local = s.get(AiProviderKind::LocalLlama).unwrap();
        assert_eq!(local.model, "qwen-4-35b-a3b");
        assert_eq!(local.base_url, "http://127.0.0.1:8780/v1");
        assert!(local.endpoint_path.is_empty());
        // normalize() backfills the four missing cloud providers and default endpoint_path.
        s.normalize();
        assert_eq!(s.providers.len(), 5);
        assert_eq!(
            s.get(AiProviderKind::LocalLlama).unwrap().endpoint_path,
            "/v1/chat/completions"
        );
        assert_eq!(
            s.get(AiProviderKind::Claude).unwrap().endpoint_path,
            "/v1/messages"
        );
        assert_eq!(s.get(AiProviderKind::Gemini).unwrap().endpoint_path, "");
    }

    #[test]
    fn custom_base_url_and_endpoint_path_round_trip() {
        let mut s = AiProviderSettings::default();
        let local = s.get_mut(AiProviderKind::LocalLlama);
        local.base_url = "http://127.0.0.1:11434".to_string();
        local.endpoint_path = "/api/chat".to_string();
        let json = serde_json::to_string(&s).unwrap();
        let restored: AiProviderSettings = serde_json::from_str(&json).unwrap();
        let local_r = restored.get(AiProviderKind::LocalLlama).unwrap();
        assert_eq!(local_r.base_url, "http://127.0.0.1:11434");
        assert_eq!(local_r.endpoint_path, "/api/chat");
    }

    #[test]
    fn mask_secret_never_exposes_raw_value() {
        assert_eq!(mask_secret(""), None);
        assert_eq!(mask_secret("   "), None);
        assert_eq!(mask_secret("abc"), Some("••••".to_string()));
        assert_eq!(
            mask_secret("sk-ant-1234567890"),
            Some("••••7890".to_string())
        );
    }

    #[test]
    fn custom_topics_keep_unique_slugs_and_apply_refinement_notes() {
        let bread = refine_goal_locally(&GoalRefineRequest {
            raw_topic: "Sourdough bread baking".into(),
            reason: "Just curious".into(),
            daily_goal: "10 min".into(),
            refinement_notes: vec![],
        });
        assert_eq!(bread.course_slug, "sourdough-bread-baking");
        assert!(bread.refined_title.contains("Sourdough bread baking"));

        let bread_refined = refine_goal_locally(&GoalRefineRequest {
            raw_topic: "Sourdough bread baking".into(),
            reason: "Just curious".into(),
            daily_goal: "10 min".into(),
            refinement_notes: vec!["focus on starter maintenance".into()],
        });
        assert!(
            bread_refined
                .summary
                .contains("focus on starter maintenance")
        );
        assert!(bread_refined.refined_title.contains("starter maintenance"));

        let k8s = refine_goal_locally(&GoalRefineRequest {
            raw_topic: "Kubernetes CNI".into(),
            reason: "Career".into(),
            daily_goal: "20 min".into(),
            refinement_notes: vec![],
        });
        assert_eq!(k8s.course_slug, "kubernetes-cni");
        assert!(k8s.suggested_sources.iter().any(|s| s.contains("Official")));
    }

    #[test]
    fn pronunciation_rule_and_universal_resolver_handle_any_language() {
        assert!(PRONUNCIATION_SYSTEM_RULE.contains("pronunciation"));
        assert!(PRONUNCIATION_SYSTEM_RULE.contains("Arabic"));
        assert!(PRONUNCIATION_SYSTEM_RULE.contains("NEVER put the translated meaning"));

        assert_eq!(
            crate::pronunciation_for(Some("marhaban"), "مرحبا"),
            Some("marhaban".to_string())
        );
        assert_eq!(
            crate::pronunciation_for(Some("throo"), "through"),
            Some("throo".to_string())
        );
        assert_eq!(
            crate::pronunciation_for(None, "こんにちは"),
            Some("konnichiwa".to_string())
        );
        assert_eq!(crate::pronunciation_for(None, "std::vector<int>"), None);
    }

    #[test]
    fn legacy_choice_and_srs_card_json_deserialize_without_pronunciation() {
        let ch: crate::Choice = serde_json::from_str(r#"{"text":"bonjour"}"#).unwrap();
        assert_eq!(ch.pronunciation, None);
        let card: crate::SrsCard = serde_json::from_str(
            r#"{"card_id":"c1","front":"hello","back":"hi","hint":null,"unit_id":"1","source_id":"s1","memory":null,"scheduled_days":0,"due_ts":0,"last_review_ts":null,"reps":0,"lapses":0}"#,
        )
        .unwrap();
        assert_eq!(card.pronunciation, None);
    }

    #[test]
    fn combined_rules_include_pronunciation_practical_and_video() {
        let rules = combined_ai_system_rules();
        assert!(rules.contains("PRONUNCIATION RULE"));
        assert!(rules.contains("PRACTICAL LAB & FILE FORMAT RULE"));
        assert!(rules.contains("VIDEO SNIPPET RULE"));
        assert!(rules.contains("TEACH-FIRST LESSON RULE"));
        assert!(rules.contains("SOCRATIC TUTOR & DYNAMIC DIAGRAMS RULE"));
    }
}
