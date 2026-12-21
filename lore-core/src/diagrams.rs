//! Brilliant-style dynamic animated visual diagrams & anti-cheating Socratic Pip tutor (`lore-core`).
//!
//! Rules enforced deterministically across BOTH offline preview and live AI providers:
//! - Pip guides understanding based on completed lessons and alternative mental models.
//! - Pip NEVER gives direct answers to exercises/tests or completes tasks for the learner.
//! - Diagrams are generated **dynamically** from typed specs (`graph_spec`, `vectors`,
//!   `bars`, `nodes`) and attached **only when appropriate** (explicit request or a
//!   concept that genuinely benefits from a visual).

use serde::{Deserialize, Serialize};

const ALLOWED_COLORS: [&str; 7] = [
    "#14B8A6", "#FFB020", "#7C5CFF", "#FF5A5F", "#3B82F6", "#FF7A45", "#2E2A5A",
];

fn safe_color(raw: &str, fallback: &str) -> String {
    let up = raw.trim().to_ascii_uppercase();
    for c in ALLOWED_COLORS {
        if up == c.to_ascii_uppercase() {
            return c.to_string();
        }
    }
    fallback.to_string()
}

fn finite_clamp(v: f64, lo: f64, hi: f64, fallback: f64) -> f64 {
    if v.is_finite() {
        v.clamp(lo, hi.max(lo))
    } else {
        fallback
    }
}

/// Family of Brilliant-style animated visual diagram/graph.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiagramKind {
    /// Math/algebra/calculus/trig/kinematics dynamic function curve.
    FunctionGraph,
    /// Physics free-body or 2D vector diagram with live resultant `F_net`.
    ForceVector,
    /// Physics/science swinging pendulum with live `PE`/`KE` or custom comparison bars.
    EnergyBalance,
    /// Step-by-step animated 2–4 node concept flow diagram for CS/systems/languages.
    ConceptFlow,
}

impl DiagramKind {
    pub fn id(self) -> &'static str {
        match self {
            DiagramKind::FunctionGraph => "function_graph",
            DiagramKind::ForceVector => "force_vector",
            DiagramKind::EnergyBalance => "energy_balance",
            DiagramKind::ConceptFlow => "concept_flow",
        }
    }
}

/// Dynamic curve family evaluated live in SVG by `lore-web`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "curve", rename_all = "snake_case")]
pub enum GraphCurveKind {
    Quadratic {
        a: f64,
        #[serde(default)]
        b: f64,
        #[serde(default)]
        c: f64,
    },
    Sine {
        amplitude: f64,
        frequency: f64,
        #[serde(default)]
        phase: f64,
    },
    Linear {
        slope: f64,
        #[serde(default)]
        intercept: f64,
    },
    Exponential {
        scale: f64,
        rate: f64,
    },
    Points {
        points: Vec<(f64, f64)>,
    },
}

/// Dynamic coordinate-plane graph definition emitted by AI models or local generators.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DynamicGraphSpec {
    #[serde(default = "default_x_label")]
    pub x_label: String,
    #[serde(default = "default_y_label")]
    pub y_label: String,
    #[serde(default = "default_x_min")]
    pub x_min: f64,
    #[serde(default = "default_x_max")]
    pub x_max: f64,
    #[serde(default = "default_y_min")]
    pub y_min: f64,
    #[serde(default = "default_y_max")]
    pub y_max: f64,
    pub curve: GraphCurveKind,
}

fn default_x_label() -> String {
    "x".into()
}
fn default_y_label() -> String {
    "y".into()
}
fn default_x_min() -> f64 {
    -3.0
}
fn default_x_max() -> f64 {
    3.0
}
fn default_y_min() -> f64 {
    -2.0
}
fn default_y_max() -> f64 {
    6.0
}

/// Custom 2D vector drawn by `ForceVector` diagrams (origin at block/particle).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DynamicVector {
    pub label: String,
    /// Angle in degrees (0 = right, 90 = up, 180 = left, 270 = down).
    pub angle_deg: f64,
    pub magnitude: f64,
    #[serde(default)]
    pub color: String,
}

/// Custom bar entry drawn by `EnergyBalance` / comparison bar diagrams.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct DynamicBar {
    pub label: String,
    pub value_pct: f64,
    #[serde(default)]
    pub color: String,
}

/// Single node in a `ConceptFlow` diagram.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DiagramNode {
    pub label: String,
    pub detail: String,
}

/// Single progressive step inside a Brilliant-style diagram card.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DiagramStep {
    pub title: String,
    pub caption: String,
}

/// Structured animated visual diagram payload returned by Pip or any AI provider.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct VisualDiagram {
    pub title: String,
    pub subtitle: String,
    pub domain: String,
    pub kind: DiagramKind,
    #[serde(default)]
    pub formula: Option<String>,
    #[serde(default)]
    pub slider_label: Option<String>,
    #[serde(default)]
    pub slider_min: f64,
    #[serde(default)]
    pub slider_max: f64,
    #[serde(default = "default_step")]
    pub slider_step: f64,
    #[serde(default)]
    pub slider_default: f64,
    #[serde(default)]
    pub slider_unit: String,
    #[serde(default)]
    pub graph_spec: Option<DynamicGraphSpec>,
    #[serde(default)]
    pub vectors: Vec<DynamicVector>,
    #[serde(default)]
    pub bars: Vec<DynamicBar>,
    #[serde(default)]
    pub nodes: Vec<DiagramNode>,
    #[serde(default)]
    pub steps: Vec<DiagramStep>,
    #[serde(default)]
    pub takeaway: String,
}

fn default_step() -> f64 {
    0.1
}

/// Validate & clamp an AI-supplied `VisualDiagram` so SVG math never hits NaN/Inf,
/// excessive DOM nodes, or unsafe color values.
pub fn sanitize_diagram(mut d: VisualDiagram) -> VisualDiagram {
    let min = finite_clamp(d.slider_min, -1000.0, 1000.0, 0.0);
    let max = finite_clamp(d.slider_max, min + 0.01, 1000.0, min + 10.0);
    d.slider_min = min;
    d.slider_max = max;
    d.slider_step = finite_clamp(d.slider_step, 0.01, (max - min).max(0.01), 0.1);
    d.slider_default = finite_clamp(d.slider_default, min, max, (min + max) * 0.5);

    if let Some(mut gs) = d.graph_spec {
        let xmin = finite_clamp(gs.x_min, -1000.0, 1000.0, -3.0);
        let xmax = finite_clamp(gs.x_max, xmin + 0.1, 1000.0, xmin + 6.0);
        let ymin = finite_clamp(gs.y_min, -1000.0, 1000.0, -2.0);
        let ymax = finite_clamp(gs.y_max, ymin + 0.1, 1000.0, ymin + 8.0);
        gs.x_min = xmin;
        gs.x_max = xmax;
        gs.y_min = ymin;
        gs.y_max = ymax;
        gs.curve = match gs.curve {
            GraphCurveKind::Quadratic { a, b, c } => GraphCurveKind::Quadratic {
                a: finite_clamp(a, -20.0, 20.0, 1.0),
                b: finite_clamp(b, -20.0, 20.0, 0.0),
                c: finite_clamp(c, -100.0, 100.0, -1.0),
            },
            GraphCurveKind::Sine {
                amplitude,
                frequency,
                phase,
            } => GraphCurveKind::Sine {
                amplitude: finite_clamp(amplitude, 0.1, 20.0, 1.5),
                frequency: finite_clamp(frequency, 0.1, 10.0, 1.0),
                phase: finite_clamp(phase, -6.3, 6.3, 0.0),
            },
            GraphCurveKind::Linear { slope, intercept } => GraphCurveKind::Linear {
                slope: finite_clamp(slope, -20.0, 20.0, 1.0),
                intercept: finite_clamp(intercept, -100.0, 100.0, 0.0),
            },
            GraphCurveKind::Exponential { scale, rate } => GraphCurveKind::Exponential {
                scale: finite_clamp(scale, -20.0, 20.0, 1.0),
                rate: finite_clamp(rate, -5.0, 5.0, 0.5),
            },
            GraphCurveKind::Points { points } => GraphCurveKind::Points {
                points: points
                    .into_iter()
                    .filter(|(x, y)| x.is_finite() && y.is_finite())
                    .take(64)
                    .map(|(x, y)| (x.clamp(xmin, xmax), y.clamp(ymin, ymax)))
                    .collect(),
            },
        };
        d.graph_spec = Some(gs);
    }

    d.vectors = d
        .vectors
        .into_iter()
        .take(6)
        .enumerate()
        .map(|(i, mut v)| {
            v.angle_deg = finite_clamp(v.angle_deg, -360.0, 360.0, 0.0);
            v.magnitude = finite_clamp(v.magnitude, 0.0, 200.0, 5.0);
            let fallback = ALLOWED_COLORS[i % ALLOWED_COLORS.len()];
            v.color = safe_color(&v.color, fallback);
            v
        })
        .collect();

    d.bars = d
        .bars
        .into_iter()
        .take(5)
        .enumerate()
        .map(|(i, mut b)| {
            b.value_pct = finite_clamp(b.value_pct, 0.0, 100.0, 50.0);
            let fallback = ALLOWED_COLORS[i % ALLOWED_COLORS.len()];
            b.color = safe_color(&b.color, fallback);
            b
        })
        .collect();

    d.nodes.truncate(6);
    d.steps.truncate(6);
    d
}

/// Learner request sent when tapping Pip in a lesson, floating FAB, or `/pip`.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct PipTutorRequest {
    pub message: String,
    pub course_title: String,
    #[serde(default)]
    pub current_context: Option<String>,
    #[serde(default)]
    pub completed_lessons: Vec<String>,
    #[serde(default)]
    pub want_diagram: bool,
    /// Previous `(user, assistant)` turns for real multi-turn tutoring chat.
    #[serde(default)]
    pub history: Vec<(String, String)>,
    /// True when the learner is actively inside a quiz/exercise screen (triggers anti-cheat guard).
    #[serde(default)]
    pub is_active_quiz: bool,
}

/// Structured Socratic response from Pip with explicit anti-cheating state.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct PipTutorReply {
    pub refused_direct_answer: bool,
    pub headline: String,
    pub explanation: String,
    pub guiding_question: String,
    pub guardrail_notice: String,
    pub grounded_in_completed: Vec<String>,
    pub diagram: Option<VisualDiagram>,
}

const GUARDRAIL_NOTICE: &str = "Guided help only: Pip explains concepts with animated diagrams based on what you've studied so far — never gives direct answers or solves tasks for you.";

/// Detect whether a learner prompt asks Pip to hand over the direct answer or cheat.
pub fn is_answer_seeking_request(message: &str) -> bool {
    let lower = message.trim().to_lowercase();
    let patterns = [
        "give me the answer",
        "just tell me the answer",
        "what is the answer",
        "what's the answer",
        "whats the answer",
        "tell me which one",
        "which option is right",
        "which answer is right",
        "solve it for me",
        "solve this for me",
        "do it for me",
        "do this for me",
        "write the answer",
        "write the code for me",
        "just give me",
        "cheat",
        "answer key",
        "spoiler",
    ];
    patterns.iter().any(|p| lower.contains(p))
}

/// Decide whether attaching a dynamic visual diagram is appropriate right now.
/// Prevents spamming diagrams on casual acknowledgements like `"thanks"` or `"ok"`.
pub fn should_attach_diagram(message: &str, context: &str, want_diagram: bool) -> bool {
    if want_diagram {
        return true;
    }
    let lower = message.trim().to_lowercase();
    if [
        "thanks",
        "thank you",
        "got it",
        "makes sense",
        "ok",
        "okay",
        "cool",
        "nice",
        "cheers",
    ]
    .iter()
    .any(|ack| {
        lower == *ack
            || lower.starts_with(&format!("{ack},"))
            || lower.starts_with(&format!("{ack}!"))
    }) {
        return false;
    }
    let combined = format!("{lower} {}", context.to_lowercase());
    [
        "diagram",
        "graph",
        "visual",
        "draw",
        "plot",
        "chart",
        "show me",
        "animate",
        "struggl",
        "confus",
        "don't get",
        "dont get",
        "stuck",
        "explain",
        "how does",
        "why does",
        "physics",
        "force",
        "newton",
        "friction",
        "vector",
        "projectile",
        "incline",
        "energy",
        "pendulum",
        "sine",
        "cosine",
        "wave",
        "frequency",
        "trig",
        "exponential",
        "decay",
        "half-life",
        "growth",
        "linear",
        "slope",
        "gradient",
        "math",
        "parabola",
        "quadratic",
        "ownership",
        "borrow",
        "pointer",
        "packet",
        "handshake",
        "flow",
    ]
    .iter()
    .any(|k| combined.contains(k))
}

/// Generate a typed, dynamic Brilliant-style interactive visual diagram tailored to the topic hint.
pub fn generate_visual_diagram(topic_hint: &str) -> VisualDiagram {
    let lower = topic_hint.to_lowercase();

    // Dynamic 2D angled vectors (projectiles / inclined plane / components)
    if lower.contains("projectile")
        || lower.contains("incline")
        || lower.contains("ramp")
        || lower.contains("2d vector")
        || lower.contains("component")
    {
        return sanitize_diagram(VisualDiagram {
            title: "2D Vector Addition Explorer".into(),
            subtitle: "Scale the launch vector and watch the resultant shift live".into(),
            domain: "Physics".into(),
            kind: DiagramKind::ForceVector,
            formula: Some("R = A + B".into()),
            slider_label: Some("Launch magnitude (A)".into()),
            slider_min: 2.0,
            slider_max: 20.0,
            slider_step: 1.0,
            slider_default: 12.0,
            slider_unit: " N".into(),
            graph_spec: None,
            vectors: vec![
                DynamicVector {
                    label: "A".into(),
                    angle_deg: 35.0,
                    magnitude: 12.0,
                    color: "#FFB020".into(),
                },
                DynamicVector {
                    label: "B".into(),
                    angle_deg: -15.0,
                    magnitude: 8.0,
                    color: "#7C5CFF".into(),
                },
            ],
            bars: vec![],
            nodes: vec![],
            steps: vec![
                DiagramStep {
                    title: "Split into horizontal & vertical".into(),
                    caption: "Each angled vector decomposes into cos(θ) horizontally and sin(θ) vertically.".into(),
                },
                DiagramStep {
                    title: "Add matching components".into(),
                    caption: "Combine Rx = ΣFx and Ry = ΣFy separately before finding the total arrow.".into(),
                },
                DiagramStep {
                    title: "Read resultant direction".into(),
                    caption: "Teal arrow R shows the exact combined pull and angle acting on the object.".into(),
                },
            ],
            takeaway: "Vectors add tip-to-tail (or component-by-component), never just raw numbers.".into(),
        });
    }

    // Physics: Forces / Newton's laws / Free-body diagram (generic "physics" only if not waves/energy)
    if lower.contains("force")
        || lower.contains("newton")
        || lower.contains("friction")
        || lower.contains("gravity")
        || lower.contains("vector")
        || lower.contains("mechanics")
        || (lower.contains("physics")
            && !lower.contains("energy")
            && !lower.contains("pendulum")
            && !lower.contains("sine")
            && !lower.contains("cosine")
            && !lower.contains("wave")
            && !lower.contains("frequency")
            && !lower.contains("exponential")
            && !lower.contains("half-life")
            && !lower.contains("decay")
            && !lower.contains("parabola")
            && !lower.contains("linear"))
    {
        return sanitize_diagram(VisualDiagram {
            title: "Free-Body Force Balance".into(),
            subtitle: "Slide the applied push force and watch the net vector shift".into(),
            domain: "Physics".into(),
            kind: DiagramKind::ForceVector,
            formula: Some("F_net = F − f".into()),
            slider_label: Some("Applied push (F)".into()),
            slider_min: 0.0,
            slider_max: 20.0,
            slider_step: 1.0,
            slider_default: 12.0,
            slider_unit: "N".into(),
            graph_spec: None,
            vectors: vec![],
            bars: vec![],
            nodes: vec![],
            steps: vec![
                DiagramStep {
                    title: "Vertical pair cancels".into(),
                    caption: "Normal force N balances weight mg on a flat surface, so vertical net force is 0 N.".into(),
                },
                DiagramStep {
                    title: "Friction resists motion".into(),
                    caption: "Kinetic friction pushes left with f = 6 N whenever you push the block right.".into(),
                },
                DiagramStep {
                    title: "Compare push vs friction".into(),
                    caption: "When F > 6 N, F_net points right and the block accelerates; at 6 N, speed stays steady.".into(),
                },
            ],
            takeaway: "Motion changes only when opposing forces are unbalanced (F_net ≠ 0).".into(),
        });
    }

    // Trig / Waves: Sine & cosine wave graph
    if lower.contains("sine")
        || lower.contains("sin(")
        || lower.contains("cosine")
        || lower.contains("trig")
        || lower.contains("wave")
        || lower.contains("frequency")
        || lower.contains("oscillat")
        || lower.contains("ac circuit")
    {
        return sanitize_diagram(VisualDiagram {
            title: "Interactive Sine Wave Explorer".into(),
            subtitle: "Adjust frequency (f) to pack more or fewer cycles into one window".into(),
            domain: "Math".into(),
            kind: DiagramKind::FunctionGraph,
            formula: Some("y = A·sin(f·x)".into()),
            slider_label: Some("Frequency (f)".into()),
            slider_min: 0.5,
            slider_max: 3.0,
            slider_step: 0.1,
            slider_default: 1.2,
            slider_unit: " Hz".into(),
            graph_spec: Some(DynamicGraphSpec {
                x_label: "x".into(),
                y_label: "y".into(),
                x_min: -3.2,
                x_max: 3.2,
                y_min: -2.2,
                y_max: 2.2,
                curve: GraphCurveKind::Sine {
                    amplitude: 1.5,
                    frequency: 1.2,
                    phase: 0.0,
                },
            }),
            vectors: vec![],
            bars: vec![],
            nodes: vec![],
            steps: vec![
                DiagramStep {
                    title: "Amplitude sets height".into(),
                    caption: "The wave swings smoothly between −A and +A around the horizontal midline.".into(),
                },
                DiagramStep {
                    title: "Frequency compresses time".into(),
                    caption: "Doubling f doubles how many full peaks appear across the same x range.".into(),
                },
                DiagramStep {
                    title: "Zero-crossings stay evenly spaced".into(),
                    caption: "Every cycle repeats identically — periodic motion in math, sound, and physics.".into(),
                },
            ],
            takeaway: "Amplitude controls peak height; frequency controls how tightly cycles repeat.".into(),
        });
    }

    // Exponential growth / decay / half-life
    if lower.contains("exponential")
        || lower.contains("half-life")
        || lower.contains("half life")
        || lower.contains("decay")
        || lower.contains("compound")
        || lower.contains("radioactive")
    {
        return sanitize_diagram(VisualDiagram {
            title: "Exponential Growth & Decay".into(),
            subtitle: "Slide the rate (k) from decay (< 0) through flat (0) into rapid growth".into(),
            domain: "Science".into(),
            kind: DiagramKind::FunctionGraph,
            formula: Some("y = e^(k·x)".into()),
            slider_label: Some("Rate (k)".into()),
            slider_min: -1.5,
            slider_max: 1.5,
            slider_step: 0.1,
            slider_default: 0.6,
            slider_unit: "".into(),
            graph_spec: Some(DynamicGraphSpec {
                x_label: "t".into(),
                y_label: "y".into(),
                x_min: -2.0,
                x_max: 3.0,
                y_min: -0.5,
                y_max: 6.0,
                curve: GraphCurveKind::Exponential {
                    scale: 1.0,
                    rate: 0.6,
                },
            }),
            vectors: vec![],
            bars: vec![],
            nodes: vec![],
            steps: vec![
                DiagramStep {
                    title: "Anchor at (0, 1)".into(),
                    caption: "Because e⁰ = 1, the curve crosses y = 1 no matter what rate k you pick.".into(),
                },
                DiagramStep {
                    title: "Positive k compounds upward".into(),
                    caption: "Each step multiplies by a constant factor rather than adding a fixed amount.".into(),
                },
                DiagramStep {
                    title: "Negative k shrinks toward 0".into(),
                    caption: "Radioactive half-life and cooling curves halve repeatedly without reaching zero.".into(),
                },
            ],
            takeaway: "Exponential change multiplies by the same factor on every equal step.".into(),
        });
    }

    // Linear slope / gradient / rate of change
    if lower.contains("linear") || lower.contains("gradient") || lower.contains("y = mx") {
        return sanitize_diagram(VisualDiagram {
            title: "Linear Slope Explorer".into(),
            subtitle: "Adjust slope (m) to see how rise over run tilts the line".into(),
            domain: "Math".into(),
            kind: DiagramKind::FunctionGraph,
            formula: Some("y = m·x + 1".into()),
            slider_label: Some("Slope (m)".into()),
            slider_min: -2.5,
            slider_max: 2.5,
            slider_step: 0.1,
            slider_default: 1.0,
            slider_unit: "".into(),
            graph_spec: Some(DynamicGraphSpec {
                x_label: "x".into(),
                y_label: "y".into(),
                x_min: -3.0,
                x_max: 3.0,
                y_min: -4.0,
                y_max: 6.0,
                curve: GraphCurveKind::Linear {
                    slope: 1.0,
                    intercept: 1.0,
                },
            }),
            vectors: vec![],
            bars: vec![],
            nodes: vec![],
            steps: vec![
                DiagramStep {
                    title: "Fixed y-intercept".into(),
                    caption: "At x = 0, y always equals the intercept b = 1 — the pivot point.".into(),
                },
                DiagramStep {
                    title: "Rise over run".into(),
                    caption: "Moving +1 right shifts y up or down by exactly m units every time.".into(),
                },
                DiagramStep {
                    title: "Sign sets tilt".into(),
                    caption: "Positive slopes climb right; negative slopes fall; zero stays completely flat.".into(),
                },
            ],
            takeaway: "A line changes at a constant rate m everywhere along its length.".into(),
        });
    }

    // Physics / Science: Energy conservation & swinging pendulum
    if lower.contains("energy")
        || lower.contains("pendulum")
        || lower.contains("kinetic")
        || lower.contains("potential")
        || lower.contains("chemistry")
        || lower.contains("atom")
        || lower.contains("science")
    {
        return sanitize_diagram(VisualDiagram {
            title: "Conservation of Energy".into(),
            subtitle: "Raise the release angle to see potential and kinetic energy trade places".into(),
            domain: "Science".into(),
            kind: DiagramKind::EnergyBalance,
            formula: Some("PE + KE = constant".into()),
            slider_label: Some("Release angle".into()),
            slider_min: 10.0,
            slider_max: 80.0,
            slider_step: 5.0,
            slider_default: 45.0,
            slider_unit: "°".into(),
            graph_spec: None,
            vectors: vec![],
            bars: vec![],
            nodes: vec![],
            steps: vec![
                DiagramStep {
                    title: "Highest point = all PE".into(),
                    caption: "At the peak of its swing the bob pauses briefly: speed is 0, stored height energy peaks.".into(),
                },
                DiagramStep {
                    title: "Bottom point = peak KE".into(),
                    caption: "As gravity pulls the bob down, stored potential energy converts smoothly into speed.".into(),
                },
                DiagramStep {
                    title: "Total stays locked".into(),
                    caption: "Ignoring air drag, PE + KE stays constant throughout every single swing.".into(),
                },
            ],
            takeaway: "Energy changes form between height (PE) and motion (KE) without disappearing.".into(),
        });
    }

    // Math: Function graphs / parabola / calculus / kinematics
    if lower.contains("parabola")
        || lower.contains("quadratic")
        || lower.contains("graph")
        || lower.contains("slope")
        || lower.contains("derivative")
        || lower.contains("calculus")
        || lower.contains("function")
        || lower.contains("algebra")
        || lower.contains("equation")
        || lower.contains("curve")
        || lower.contains("velocity")
        || lower.contains("math")
    {
        return sanitize_diagram(VisualDiagram {
            title: "Interactive Parabola Explorer".into(),
            subtitle: "Adjust curvature (a) to see how the curve steepens and bends".into(),
            domain: "Math".into(),
            kind: DiagramKind::FunctionGraph,
            formula: Some("y = a·x² − 1".into()),
            slider_label: Some("Curvature (a)".into()),
            slider_min: 0.2,
            slider_max: 2.0,
            slider_step: 0.1,
            slider_default: 0.8,
            slider_unit: "".into(),
            graph_spec: Some(DynamicGraphSpec {
                x_label: "x".into(),
                y_label: "y".into(),
                x_min: -3.0,
                x_max: 3.0,
                y_min: -2.0,
                y_max: 6.0,
                curve: GraphCurveKind::Quadratic {
                    a: 0.8,
                    b: 0.0,
                    c: -1.0,
                },
            }),
            vectors: vec![],
            bars: vec![],
            nodes: vec![],
            steps: vec![
                DiagramStep {
                    title: "Anchor at the vertex".into(),
                    caption: "At x = 0, the x² term vanishes so the curve always bottoms out at (0, −1).".into(),
                },
                DiagramStep {
                    title: "Bigger a = steeper walls".into(),
                    caption: "Doubling a doubles y-growth for every step away from zero, narrowing the U-shape.".into(),
                },
                DiagramStep {
                    title: "Symmetry saves work".into(),
                    caption: "Because (−x)² = x², points left and right of the y-axis always match in height.".into(),
                },
            ],
            takeaway: "The coefficient a controls steepness; the constant shifts the vertex vertically.".into(),
        });
    }

    // Programming: C++ RAII / Rust ownership & borrowing
    if lower.contains("c++")
        || lower.contains("cpp")
        || lower.contains("raii")
        || lower.contains("unique_ptr")
    {
        return sanitize_diagram(VisualDiagram {
            title: "C++ RAII & Resource Lifetime".into(),
            subtitle: "Trace how constructors acquire and destructors release resources automatically".into(),
            domain: "C++".into(),
            kind: DiagramKind::ConceptFlow,
            formula: Some("Construct → Use → ~Destroy".into()),
            slider_label: None,
            slider_min: 0.0,
            slider_max: 1.0,
            slider_step: 1.0,
            slider_default: 0.0,
            slider_unit: "".into(),
            graph_spec: None,
            vectors: vec![],
            bars: vec![],
            nodes: vec![
                DiagramNode {
                    label: "Acquire".into(),
                    detail: "std::make_unique or std::vector allocates memory in its constructor.".into(),
                },
                DiagramNode {
                    label: "Borrow".into(),
                    detail: "Pass const T& into functions to read cleanly with zero copies.".into(),
                },
                DiagramNode {
                    label: "Release".into(),
                    detail: "Leaving scope triggers the destructor automatically — no raw delete.".into(),
                },
            ],
            steps: vec![
                DiagramStep {
                    title: "Tie memory to scope".into(),
                    caption: "Smart pointers and containers own heap memory safely inside stack objects.".into(),
                },
                DiagramStep {
                    title: "Prefer const references".into(),
                    caption: "Borrow with const T& instead of copying large vectors or passing owning raw pointers.".into(),
                },
                DiagramStep {
                    title: "Automatic cleanup".into(),
                    caption: "Even if a function returns early or throws, destructors still free every byte.".into(),
                },
            ],
            takeaway: "Let C++ destructors own cleanup via std::vector and std::unique_ptr.".into(),
        });
    }

    if lower.contains("rust")
        || lower.contains("borrow")
        || lower.contains("owner")
        || lower.contains("pointer")
        || lower.contains("memory")
    {
        return sanitize_diagram(VisualDiagram {
            title: "Ownership & Borrowing Flow".into(),
            subtitle: "Tap each stage to trace who holds control of a value in memory".into(),
            domain: "Programming".into(),
            kind: DiagramKind::ConceptFlow,
            formula: Some("Owner → &T Borrow → Drop".into()),
            slider_label: None,
            slider_min: 0.0,
            slider_max: 1.0,
            slider_step: 1.0,
            slider_default: 0.0,
            slider_unit: "".into(),
            graph_spec: None,
            vectors: vec![],
            bars: vec![],
            nodes: vec![
                DiagramNode {
                    label: "Owner".into(),
                    detail: "One binding owns the heap buffer and controls its lifetime.".into(),
                },
                DiagramNode {
                    label: "Borrow (&T)".into(),
                    detail: "Readers inspect the data without copying or freeing it.".into(),
                },
                DiagramNode {
                    label: "Scope Ends".into(),
                    detail: "Memory is freed exactly once when the owner leaves scope.".into(),
                },
            ],
            steps: vec![
                DiagramStep {
                    title: "Single clear owner".into(),
                    caption: "Only one variable is responsible for cleaning up a heap value.".into(),
                },
                DiagramStep {
                    title: "Safe temporary access".into(),
                    caption: "Many immutable borrows (&T) can read safely, or one mutable borrow (&mut T).".into(),
                },
                DiagramStep {
                    title: "Deterministic cleanup".into(),
                    caption: "No dangling pointers or double-frees — checked at compile time.".into(),
                },
            ],
            takeaway: "Ask: who owns this data right now, and who is only borrowing a view?".into(),
        });
    }

    // Cyber / Networking flow
    if lower.contains("wireshark")
        || lower.contains("pcap")
        || lower.contains("tcp")
        || lower.contains("http")
        || lower.contains("packet")
        || lower.contains("network")
    {
        return sanitize_diagram(VisualDiagram {
            title: "TCP / HTTP Packet Flow".into(),
            subtitle: "Trace how a display filter narrows traffic between two hosts".into(),
            domain: "Cyber / Net".into(),
            kind: DiagramKind::ConceptFlow,
            formula: Some("SYN → Handshake → HTTP".into()),
            slider_label: None,
            slider_min: 0.0,
            slider_max: 1.0,
            slider_step: 1.0,
            slider_default: 0.0,
            slider_unit: "".into(),
            graph_spec: None,
            vectors: vec![],
            bars: vec![],
            nodes: vec![
                DiagramNode {
                    label: "Client SYN".into(),
                    detail: "Source opens a connection targeting port 80 (HTTP).".into(),
                },
                DiagramNode {
                    label: "Filter Match".into(),
                    detail: "Display filters match header fields like protocol or port.".into(),
                },
                DiagramNode {
                    label: "Payload".into(),
                    detail: "HTTP GET/200 frames carry the readable request and response.".into(),
                },
            ],
            steps: vec![
                DiagramStep {
                    title: "Spot the endpoints".into(),
                    caption:
                        "Every packet header labels source IP, destination IP, and port numbers."
                            .into(),
                },
                DiagramStep {
                    title: "Narrow with a filter".into(),
                    caption:
                        "Filtering hides unrelated background noise so conversations stand out."
                            .into(),
                },
                DiagramStep {
                    title: "Read the exchange".into(),
                    caption: "Follow the sequence from handshake through request and status reply."
                        .into(),
                },
            ],
            takeaway: "Think in layers: link → IP → TCP port → application message.".into(),
        });
    }

    let is_jp = lower.contains("japanese")
        || lower.contains("greeting")
        || lower.contains("romaji")
        || lower.contains("phrase");
    if is_jp {
        sanitize_diagram(VisualDiagram {
            title: "How Japanese Phrases Fit Together".into(),
            subtitle: "Tap each step to connect context, politeness, and spoken sound".into(),
            domain: "Language".into(),
            kind: DiagramKind::ConceptFlow,
            formula: Some("Context → Politeness → Sound".into()),
            slider_label: None,
            slider_min: 0.0,
            slider_max: 1.0,
            slider_step: 1.0,
            slider_default: 0.0,
            slider_unit: "".into(),
            graph_spec: None,
            vectors: vec![],
            bars: vec![],
            nodes: vec![
                DiagramNode {
                    label: "Context".into(),
                    detail: "Notice time of day or whether it is a first meeting.".into(),
                },
                DiagramNode {
                    label: "Politeness".into(),
                    detail: "Longer endings like -masu / -desu signal polite speech.".into(),
                },
                DiagramNode {
                    label: "Sound".into(),
                    detail: "Read aloud using phonetic romaji beats before memorizing kanji.".into(),
                },
            ],
            steps: vec![
                DiagramStep {
                    title: "Start with the situation".into(),
                    caption: "Japanese greetings pivot on when you speak and who you are greeting.".into(),
                },
                DiagramStep {
                    title: "Spot the polite tail".into(),
                    caption: "Ending words carry the tone — polite forms soften requests and introductions.".into(),
                },
                DiagramStep {
                    title: "Anchor with sound".into(),
                    caption: "Pair the spoken syllable rhythm with its written form to build faster recall.".into(),
                },
            ],
            takeaway: "Match the situation first, then pick the polite ending that fits.".into(),
        })
    } else {
        sanitize_diagram(VisualDiagram {
            title: "Concept Breakdown Flow".into(),
            subtitle: "Step through the core idea one layer at a time".into(),
            domain: "Concept".into(),
            kind: DiagramKind::ConceptFlow,
            formula: Some("Idea → Pattern → Check".into()),
            slider_label: None,
            slider_min: 0.0,
            slider_max: 1.0,
            slider_step: 1.0,
            slider_default: 0.0,
            slider_unit: "".into(),
            graph_spec: None,
            vectors: vec![],
            bars: vec![],
            nodes: vec![
                DiagramNode {
                    label: "Core Idea".into(),
                    detail: "State the rule in one plain sentence without jargon.".into(),
                },
                DiagramNode {
                    label: "Pattern".into(),
                    detail: "Link it to an example you have already seen in this course.".into(),
                },
                DiagramNode {
                    label: "Your Check".into(),
                    detail: "Predict what changes if one input shifts slightly.".into(),
                },
            ],
            steps: vec![
                DiagramStep {
                    title: "Strip back the jargon".into(),
                    caption: "Focus on what the concept does before memorizing its formal label."
                        .into(),
                },
                DiagramStep {
                    title: "Connect what you know".into(),
                    caption: "Compare it against the closest idea from your completed lessons."
                        .into(),
                },
                DiagramStep {
                    title: "Test a small change".into(),
                    caption: "Predict the outcome on a tiny case to lock the intuition in.".into(),
                },
            ],
            takeaway: "If you can predict what happens when one piece changes, you own the idea."
                .into(),
        })
    }
}

/// Build a safe, Socratic, anti-cheating Pip tutor reply with a dynamic diagram when appropriate.
pub fn build_pip_tutor_reply(req: &PipTutorRequest) -> PipTutorReply {
    let refused = is_answer_seeking_request(&req.message);
    let ctx = req.current_context.as_deref().unwrap_or("");
    let combined_topic = format!("{} {} {}", req.message, ctx, req.course_title);
    let include_diagram = refused || should_attach_diagram(&req.message, ctx, req.want_diagram);
    let diagram = include_diagram.then(|| generate_visual_diagram(&combined_topic));

    let grounded_in_completed = if req.completed_lessons.is_empty() {
        vec!["Current unit foundations".to_string()]
    } else {
        req.completed_lessons.iter().take(4).cloned().collect()
    };

    if refused {
        let diag_kind = diagram
            .as_ref()
            .map(|d| d.domain.as_str())
            .unwrap_or("concept");
        let guiding_question = match diagram.as_ref().map(|d| d.kind) {
            Some(DiagramKind::ForceVector) => {
                "Slide the force magnitude in the diagram: what has to be true for the net force arrow to point right?".into()
            }
            Some(DiagramKind::EnergyBalance) => {
                "Look at the PE and KE bars when the bob hits the bottom: which bar empties so the other fills?".into()
            }
            Some(DiagramKind::FunctionGraph) => {
                "Move the slider in the graph: which anchor point stays pinned while the curve changes?".into()
            }
            _ => "Using the first two stages of the diagram, which clue rules out at least one wrong choice?".into(),
        };
        return PipTutorReply {
            refused_direct_answer: true,
            headline: "No shortcuts — let's reason it out together".into(),
            explanation: format!(
                "I can't give you the answer or complete this task for you — that would rob you of the practice. Instead, here is an interactive {diag_kind} visual built around what you've studied so far so you can spot the pattern yourself."
            ),
            guiding_question,
            guardrail_notice: GUARDRAIL_NOTICE.into(),
            grounded_in_completed,
            diagram,
        };
    }

    if diagram.is_none() {
        return PipTutorReply {
            refused_direct_answer: false,
            headline: "Keep going — you've got this".into(),
            explanation: "Glad that clicked! No diagram needed for this one — jump back in and test your intuition on the next question.".into(),
            guiding_question: "Ready to try explaining that rule in one sentence before you answer?".into(),
            guardrail_notice: GUARDRAIL_NOTICE.into(),
            grounded_in_completed,
            diagram: None,
        };
    }

    let (headline, explanation, guiding_question) = match diagram.as_ref().map(|d| (d.kind, d.graph_spec.as_ref().map(|g| &g.curve))) {
        Some((DiagramKind::ForceVector, _)) => (
            "Think of forces like a tug-of-war".into(),
            "Ignore the wording for a moment and picture arrows pulling from the same center. Only the combined leftover arrow (resultant / F_net) changes velocity.".into(),
            "If you increase the applied push arrow above the opposing friction arrow, which way does F_net point?".into(),
        ),
        Some((DiagramKind::EnergyBalance, _)) => (
            "Picture two buckets pouring into each other".into(),
            "Instead of memorizing equations, imagine Potential Energy (height) and Kinetic Energy (speed) as two linked buckets. When one pours out, the other fills by the exact same amount.".into(),
            "Raise the release angle: why does the bob move faster when it passes straight through the bottom?".into(),
        ),
        Some((DiagramKind::FunctionGraph, Some(GraphCurveKind::Sine { .. }))) => (
            "See the wave repeat in equal beats".into(),
            "Watch the wave oscillate symmetrically above and below the axis. Nudging frequency packs more complete cycles into the exact same horizontal window without changing peak height.".into(),
            "If you double the frequency slider, how many more peaks fit between the left and right edges?".into(),
        ),
        Some((DiagramKind::FunctionGraph, Some(GraphCurveKind::Exponential { .. }))) => (
            "Multiplying beats adding every time".into(),
            "Slide the rate k from negative (decay) to positive (growth): notice the curve always crosses (0, 1) because multiplying by e⁰ leaves the starting value untouched.".into(),
            "What happens to the right-hand tail when k flips from +0.5 to −0.5?".into(),
        ),
        Some((DiagramKind::FunctionGraph, Some(GraphCurveKind::Linear { .. }))) => (
            "Hold the intercept steady, tilt the line".into(),
            "Every linear equation pivots around its y-intercept while the slope m sets how much y rises for each +1 step along x.".into(),
            "When you make slope m negative, does the line climb or descend from left to right?".into(),
        ),
        Some((DiagramKind::FunctionGraph, _)) => (
            "Watch what stays fixed as the curve bends".into(),
            "Rather than plugging in ten numbers at once, anchor your eyes on the vertex (0, −1) and nudge the curvature slider (a) to see how squaring stretches values further out.".into(),
            "When you double the curvature slider (a), does the bottom point move or stay pinned?".into(),
        ),
        _ => (
            "Here's a fresh angle using a visual flow".into(),
            format!(
                "Let's zoom out from '{}' and trace how each piece hands off to the next in the animated diagram below. Tap through steps 1 → 3 to connect it to what you've already completed.",
                if ctx.is_empty() { &req.course_title } else { ctx }
            ),
            "Which of the three stages in the diagram feels fuzzier — the starting trigger, the middle rule, or the final result?".into(),
        ),
    };

    PipTutorReply {
        refused_direct_answer: false,
        headline,
        explanation,
        guiding_question,
        guardrail_notice: GUARDRAIL_NOTICE.into(),
        grounded_in_completed,
        diagram,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answer_seeking_requests_are_refused_with_guided_help() {
        for prompt in [
            "Just give me the answer",
            "Can you solve this for me?",
            "what's the answer to question 2",
            "Do it for me so I can finish",
        ] {
            assert!(
                is_answer_seeking_request(prompt),
                "missed refusal: {prompt}"
            );
            let reply = build_pip_tutor_reply(&PipTutorRequest {
                message: prompt.into(),
                course_title: "Physics".into(),
                current_context: Some("Forces and friction".into()),
                completed_lessons: vec!["1.1".into()],
                want_diagram: false,
                history: vec![],
                is_active_quiz: true,
            });
            assert!(reply.refused_direct_answer);
            assert!(reply.diagram.is_some());
            assert!(!reply.guiding_question.is_empty());
            assert!(
                reply
                    .guardrail_notice
                    .contains("never gives direct answers")
            );
        }
    }

    #[test]
    fn dynamic_curves_vectors_and_sanitizer_work_safely() {
        let sine = generate_visual_diagram("I need help with sine wave frequency");
        assert_eq!(sine.kind, DiagramKind::FunctionGraph);
        assert!(matches!(
            sine.graph_spec.as_ref().map(|g| &g.curve),
            Some(GraphCurveKind::Sine { .. })
        ));

        let exp = generate_visual_diagram("radioactive half-life exponential decay");
        assert!(matches!(
            exp.graph_spec.as_ref().map(|g| &g.curve),
            Some(GraphCurveKind::Exponential { .. })
        ));

        let linear = generate_visual_diagram("linear equation y = mx + b");
        assert!(matches!(
            linear.graph_spec.as_ref().map(|g| &g.curve),
            Some(GraphCurveKind::Linear { .. })
        ));

        let vec2d = generate_visual_diagram("2d vector projectile components");
        assert_eq!(vec2d.kind, DiagramKind::ForceVector);
        assert_eq!(vec2d.vectors.len(), 2);

        let dirty = sanitize_diagram(VisualDiagram {
            title: "Test".into(),
            subtitle: "".into(),
            domain: "Math".into(),
            kind: DiagramKind::FunctionGraph,
            formula: None,
            slider_label: None,
            slider_min: f64::NAN,
            slider_max: f64::INFINITY,
            slider_step: -1.0,
            slider_default: 9999.0,
            slider_unit: "".into(),
            graph_spec: Some(DynamicGraphSpec {
                x_label: "x".into(),
                y_label: "y".into(),
                x_min: -3.0,
                x_max: 3.0,
                y_min: -2.0,
                y_max: 6.0,
                curve: GraphCurveKind::Points {
                    points: vec![(0.0, f64::NAN), (1.0, 2.0), (100.0, 100.0)],
                },
            }),
            vectors: vec![DynamicVector {
                label: "bad".into(),
                angle_deg: 45.0,
                magnitude: f64::NAN,
                color: "javascript:alert(1)".into(),
            }],
            bars: vec![],
            nodes: vec![],
            steps: vec![],
            takeaway: "".into(),
        });
        assert!(dirty.slider_default.is_finite());
        assert_eq!(dirty.vectors[0].color, "#14B8A6");
        if let Some(GraphCurveKind::Points { points }) = dirty.graph_spec.map(|g| g.curve) {
            assert_eq!(points.len(), 2);
            assert_eq!(points[1], (3.0, 6.0));
        } else {
            panic!("expected points curve");
        }
    }

    #[test]
    fn attaches_diagram_only_when_appropriate() {
        let ack = build_pip_tutor_reply(&PipTutorRequest {
            message: "Thanks, got it!".into(),
            course_title: "C++ — Core fundamentals".into(),
            current_context: None,
            completed_lessons: vec![],
            want_diagram: false,
            history: vec![],
            is_active_quiz: false,
        });
        assert!(ack.diagram.is_none(), "should not spam diagram on 'thanks'");

        let trig = build_pip_tutor_reply(&PipTutorRequest {
            message: "I'm struggling with sine waves".into(),
            course_title: "Physics".into(),
            current_context: None,
            completed_lessons: vec!["1.1 Waves".into()],
            want_diagram: false,
            history: vec![],
            is_active_quiz: false,
        });
        assert!(trig.diagram.is_some());
        assert_eq!(trig.grounded_in_completed, vec!["1.1 Waves"]);
    }
}
