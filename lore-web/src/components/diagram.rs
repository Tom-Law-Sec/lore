//! Brilliant-style dynamic animated interactive visual diagram component (`lore-web`).
//!
//! Renders typed specs emitted either locally or dynamically by any AI provider:
//! - `FunctionGraph`: evaluates `graph_spec.curve` (`Quadratic`, `Sine`, `Linear`,
//!   `Exponential`, or `Points`) live as the learner moves the slider, clipped cleanly
//!   with SVG `<clipPath>`.
//! - `ForceVector`: renders either custom 2D angled `vectors` (with live computed
//!   resultant `R = ΣFx, ΣFy`) or the classic flat-surface free-body block diagram.
//! - `EnergyBalance`: renders either custom comparison `bars` (2–5 bars) or the
//!   swinging pendulum paired with live `PE + KE = 100%` bars.
//! - `ConceptFlow`: dynamically lays out 2–4 nodes connected by animated dashed arrows.

use leptos::prelude::*;
use lore_core::{DiagramKind, DynamicGraphSpec, GraphCurveKind, VisualDiagram};

fn tick(min: f64, max: f64, k: i32) -> String {
    let n = min + (max - min) * k as f64 / 4.;
    format!("{n:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

fn map_x(x: f64, spec: &DynamicGraphSpec) -> f64 {
    let span = (spec.x_max - spec.x_min).max(0.01);
    30.0 + ((x - spec.x_min) / span) * 280.0
}

fn map_y(y: f64, spec: &DynamicGraphSpec) -> f64 {
    let span = (spec.y_max - spec.y_min).max(0.01);
    168.0 - ((y - spec.y_min) / span) * 148.0
}

fn eval_curve(spec: &DynamicGraphSpec, slider: f64, x: f64) -> f64 {
    match &spec.curve {
        GraphCurveKind::Quadratic { b, c, .. } => slider * x * x + b * x + c,
        GraphCurveKind::Sine {
            amplitude, phase, ..
        } => amplitude * (slider * x + phase).sin(),
        GraphCurveKind::Linear { intercept, .. } => slider * x + intercept,
        GraphCurveKind::Exponential { scale, .. } => scale * (slider * x).exp(),
        GraphCurveKind::Points { .. } => 0.0,
    }
}

fn dynamic_curve_svg(
    spec: &DynamicGraphSpec,
    slider: f64,
    probe: f64,
) -> (String, String, f64, f64, String) {
    let (pts, tx_math, ty_math, readout) = match &spec.curve {
        GraphCurveKind::Points { points } if !points.is_empty() => {
            let scaled: Vec<(f64, f64)> = points.to_vec();
            let s = scaled
                .iter()
                .map(|(x, y)| format!("{:.1},{:.1}", map_x(*x, spec), map_y(*y, spec)))
                .collect::<Vec<_>>()
                .join(" ");
            let last = scaled[(probe * (scaled.len() - 1) as f64).round() as usize];
            (
                s,
                last.0,
                last.1,
                format!(
                    "{} points · sample ({:.1}, {:.1})",
                    scaled.len(),
                    last.0,
                    last.1
                ),
            )
        }
        _ => {
            let mut coords = Vec::with_capacity(65);
            for i in 0..=64 {
                let x = spec.x_min + (i as f64 / 64.0) * (spec.x_max - spec.x_min);
                let y = eval_curve(spec, slider, x);
                coords.push(format!("{:.1},{:.1}", map_x(x, spec), map_y(y, spec)));
            }
            let tx = spec.x_min + probe * (spec.x_max - spec.x_min);
            let ty = eval_curve(spec, slider, tx);
            let label = match &spec.curve {
                GraphCurveKind::Quadratic { .. } => {
                    format!("a = {slider:.1} · y({tx:.2}) = {ty:.2}")
                }
                GraphCurveKind::Sine { amplitude, .. } => {
                    format!("ω = {slider:.1} rad/unit · A = {amplitude:.1} · y({tx:.1}) = {ty:.2}")
                }
                GraphCurveKind::Linear { intercept, .. } => {
                    format!("m = {slider:.1} · b = {intercept:.1} · y({tx:.1}) = {ty:.2}")
                }
                GraphCurveKind::Exponential { .. } => {
                    format!("k = {slider:.1} · y({tx:.1}) = {ty:.2}")
                }
                GraphCurveKind::Points { .. } => format!("y({tx:.1}) = {ty:.2}"),
            };
            (coords.join(" "), tx, ty, label)
        }
    };
    let axis_y = map_y(0.0, spec).clamp(20.0, 168.0);
    let area = format!(
        "M {:.1},{axis_y:.1} L {pts} L {:.1},{axis_y:.1} Z",
        map_x(spec.x_min, spec),
        map_x(spec.x_max, spec)
    );
    (
        pts,
        area,
        map_x(tx_math, spec),
        map_y(ty_math, spec),
        readout,
    )
}

#[component]
pub fn VisualDiagramView(diagram: VisualDiagram) -> impl IntoView {
    let subject = format!(
        "{}: {}. {}",
        diagram.domain, diagram.title, diagram.subtitle
    );
    let slider_val = RwSignal::new(diagram.slider_default);
    let active_step = RwSignal::new(0usize);
    let probe = RwSignal::new(0.5_f64);
    let initial = diagram.slider_default;
    let context = format!("{} {}", diagram.title, diagram.domain).to_lowercase();
    let circle = context.contains("circumference")
        || context.contains("π")
        || context.split_whitespace().any(|w| w == "pi");
    let radius = RwSignal::new(3_f64);

    let kind = diagram.kind;
    let nodes = StoredValue::new(diagram.nodes.clone());
    let steps = StoredValue::new(diagram.steps.clone());
    let vectors = StoredValue::new(diagram.vectors.clone());
    let bars = StoredValue::new(diagram.bars.clone());
    let graph_spec = StoredValue::new(diagram.graph_spec.clone().unwrap_or(DynamicGraphSpec {
        x_label: "x".into(),
        y_label: "y".into(),
        x_min: -3.0,
        x_max: 3.0,
        y_min: -2.0,
        y_max: 6.0,
        curve: GraphCurveKind::Quadratic {
            a: diagram.slider_default,
            b: 0.0,
            c: -1.0,
        },
    }));
    let slider_unit = StoredValue::new(diagram.slider_unit.clone());
    let step_count = steps.with_value(|s| s.len());

    view! {
        <div
            class="brilliant-card"
            data-testid="visual-diagram"
            data-diagram-kind=kind.id()
        >
            <div class="brilliant-head">
                <div class="brilliant-head-copy">
                    <span class="pill-badge pill-teal">{diagram.domain}</span>
                    <h4 class="brilliant-title">{diagram.title}</h4>
                    <p class="brilliant-sub">{diagram.subtitle}</p>
                </div>
                {diagram.formula.map(|f| view! {
                    <span class="brilliant-formula">{f}</span>
                })}
            </div>

            <div class="brilliant-canvas">
                {move || match kind {
                    DiagramKind::FunctionGraph => {
                        let param = slider_val.get();
                        let spec = graph_spec.get_value();
                        let (line_pts, area_d, tx, ty, readout) = dynamic_curve_svg(&spec, param,probe.get());
                        let x_axis_y = map_y(0.0, &spec).clamp(20.0, 168.0);
                        let y_axis_x = map_x(0.0, &spec).clamp(30.0, 310.0);
                        let x_lbl = spec.x_label.clone();
                        let y_lbl = spec.y_label.clone();
                        let grid=spec.clone();
                        let x_axis=spec.clone();
                        let probe_inside=(20.0..=168.0).contains(&ty) && (30.0..=310.0).contains(&tx);
                        view! {
                            <div class="plot-axis-key"><strong>{y_lbl}</strong><span>{x_lbl}</span></div>
                            <svg class="brilliant-svg" viewBox="-16 4 350 194" role="img" aria-label="Function graph with numbered scales and movable probe">
                                <defs>
                                    <linearGradient id="brilliant-area-grad" x1="0" y1="0" x2="0" y2="1">
                                        <stop offset="0%" stop-color="#14B8A6" stop-opacity="0.28" />
                                        <stop offset="100%" stop-color="#14B8A6" stop-opacity="0.02" />
                                    </linearGradient>
                                    <clipPath id="brilliant-plot-clip"><rect x="30" y="20" width="280" height="148" /></clipPath>
                                </defs>
                                <g class="brilliant-grid">
                                    {(0..=4).map(|k|{
                                        let y=168.-37.*k as f64;
                                        let label=tick(grid.y_min,grid.y_max,k);
                                        view!{
                                            <line x1="30" y1=y x2="310" y2=y/>
                                            <text class="plot-tick" x="24" y={y+3.} text-anchor="end">{label}</text>
                                        }
                                    }).collect_view()}
                                    {(0..=4).map(|k|{
                                        let x=30.+70.*k as f64;
                                        let label=tick(x_axis.x_min,x_axis.x_max,k);
                                        view!{
                                            <line x1=x y1="20" x2=x y2="168"/>
                                            <text class="plot-tick" x=x y="184" text-anchor="middle">{label}</text>
                                        }
                                    }).collect_view()}
                                </g>
                                <line class="brilliant-axis" x1="30" y1=x_axis_y x2="310" y2=x_axis_y />
                                <line class="brilliant-axis" x1=y_axis_x y1="20" x2=y_axis_x y2="168"/>
                                <g clip-path="url(#brilliant-plot-clip)">
                                    <path d=area_d fill="url(#brilliant-area-grad)" />
                                    <polyline
                                        class="brilliant-curve"
                                        fill="none"
                                        stroke="#14B8A6"
                                        stroke-width="3.5"
                                        stroke-linecap="round"
                                        stroke-linejoin="round"
                                        points=line_pts
                                    />
                                </g>
                                {probe_inside.then(||view!{
                                    <path d=format!("M30 {ty} H{tx} V168") fill="none" stroke="#E99A23" stroke-width="1.5" stroke-dasharray="4 3"/>
                                    <circle cx=tx cy=ty r="10" fill="#ED9E22" opacity="0.22"/>
                                    <circle cx=tx cy=ty r="5" fill="#E79013" stroke="white" stroke-width="2"/>
                                })}
                            </svg>
                            <p class="brilliant-readout" data-testid="diagram-live-readout">{readout}</p>
                            {(!probe_inside).then(||view!{<small>"Outside the displayed range"</small>})}
                        }.into_any()
                    }
                    DiagramKind::ForceVector => {
                        let custom_vecs = vectors.get_value();
                        if !custom_vecs.is_empty() {
                            let scale = slider_val.get();
                            let ox = 140.0_f64;
                            let oy = 114.0_f64;
                            let mut sum_x = 0.0_f64;
                            let mut sum_y = 0.0_f64;
                            let vec_items: Vec<_> = custom_vecs
                                .iter()
                                .enumerate()
                                .map(|(i, v)| {
                                    let mag = if i == 0 { scale } else { v.magnitude };
                                    let rad = v.angle_deg.to_radians();
                                    let vx = mag * rad.cos();
                                    let vy = mag * rad.sin();
                                    sum_x += vx;
                                    sum_y += vy;
                                    let len = (mag * 4.5).clamp(8.0, 92.0);
                                    let x2 = ox + len * rad.cos();
                                    let y2 = oy - len * rad.sin();
                                    let col = if v.color.is_empty() { "#FFB020".to_string() } else { v.color.clone() };
                                    let lbl = format!("{} ({mag:.0})", v.label);
                                    (x2, y2, col, lbl)
                                })
                                .collect();
                            let r_mag = (sum_x * sum_x + sum_y * sum_y).sqrt();
                            let r_ang = sum_y.atan2(sum_x).to_degrees();
                            let r_len = (r_mag * 4.0).min(115.0);
                            let rx2 = ox + r_len * r_ang.to_radians().cos();
                            let ry2 = oy - r_len * r_ang.to_radians().sin();
                            let readout = format!("Resultant R = {r_mag:.1} @ {r_ang:.0}° (Rx={sum_x:.1}, Ry={sum_y:.1})");
                            return view! {
                                <svg class="brilliant-svg" viewBox="0 0 340 190" role="img" aria-label="Dynamic 2D vector diagram">
                                    <defs>
                                        <marker id="arr-dyn-r" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
                                            <path d="M 0 0 L 10 5 L 0 10 z" fill="#14B8A6" />
                                        </marker>
                                    </defs>
                                    <g class="brilliant-grid">
                                        <line x1="28" y1=oy x2="312" y2=oy />
                                        <line x1=ox y1="20" x2=ox y2="170" />
                                    </g>
                                    {vec_items.into_iter().map(|(x2, y2, col, lbl)| view! {
                                        <line x1=ox y1=oy x2=format!("{x2:.1}") y2=format!("{y2:.1}") stroke=col.clone() stroke-width="3.5" stroke-linecap="round" />
                                        <circle cx=format!("{x2:.1}") cy=format!("{y2:.1}") r="3.5" fill=col.clone() />
                                        <text x=format!("{:.1}", x2 + 6.0) y=format!("{:.1}", y2 - 4.0) fill=col font-size="10.5" font-weight="900">{lbl}</text>
                                    }).collect_view()}
                                    <line class="brilliant-flow-dash" x1=ox y1=oy x2=format!("{rx2:.1}") y2=format!("{ry2:.1}") stroke="#14B8A6" stroke-width="4" stroke-dasharray="6 4" marker-end="url(#arr-dyn-r)" />
                                    <circle cx=ox cy=oy r="5" fill="#2E2A5A" />
                                    <text x="170" y="18" text-anchor="middle" fill="#0E8C7E" font-size="11" font-weight="900">"Resultant R = Σ vectors"</text>
                                </svg>
                                <p class="brilliant-readout" data-testid="diagram-live-readout">{readout}</p>
                            }.into_any();
                        }

                        let applied = slider_val.get();
                        let friction = 6.0_f64;
                        let fnet = applied - friction;
                        let push_len = (applied * 4.2).clamp(0.0, 90.0);
                        let push_x2 = 200.0 + push_len;
                        let fric_x2 = 140.0 - friction * 4.2;
                        let (net_color, net_dir, net_text) = if fnet > 0.1 {
                            ("#14B8A6", 1.0_f64, format!("F_net = +{fnet:.0} N → accelerates right"))
                        } else if fnet < -0.1 {
                            ("#FF7A45", -1.0_f64, format!("F_net = {fnet:.0} N ← friction wins"))
                        } else {
                            ("#FFB020", 0.0_f64, "Balanced · F_net = 0 N (steady speed)".to_string())
                        };
                        let net_len = (fnet.abs() * 4.8).min(86.0);
                        let net_x2 = 170.0 + net_dir * net_len;
                        let net_marker = if fnet > 0.0 {
                            "url(#arr-teal)"
                        } else {
                            "url(#arr-coral)"
                        };
                        view! {
                            <svg class="brilliant-svg" viewBox="0 0 340 190" role="img" aria-label="Interactive free-body force vector diagram">
                                <defs>
                                    <marker id="arr-teal" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
                                        <path d="M 0 0 L 10 5 L 0 10 z" fill="#14B8A6" />
                                    </marker>
                                    <marker id="arr-amber" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
                                        <path d="M 0 0 L 10 5 L 0 10 z" fill="#FFB020" />
                                    </marker>
                                    <marker id="arr-coral" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
                                        <path d="M 0 0 L 10 5 L 0 10 z" fill="#FF5A5F" />
                                    </marker>
                                    <marker id="arr-purple" viewBox="0 0 10 10" refX="7" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
                                        <path d="M 0 0 L 10 5 L 0 10 z" fill="#7C5CFF" />
                                    </marker>
                                </defs>
                                <line class="brilliant-axis" x1="20" y1="138" x2="320" y2="138" />
                                <g class="brilliant-grid">
                                    <line x1="36" y1="138" x2="26" y2="150" />
                                    <line x1="76" y1="138" x2="66" y2="150" />
                                    <line x1="116" y1="138" x2="106" y2="150" />
                                    <line x1="156" y1="138" x2="146" y2="150" />
                                    <line x1="196" y1="138" x2="186" y2="150" />
                                    <line x1="236" y1="138" x2="226" y2="150" />
                                    <line x1="276" y1="138" x2="266" y2="150" />
                                </g>
                                <rect x="140" y="84" width="60" height="54" rx="10" fill="#2E2A5A" stroke="#3F3880" stroke-width="2.5" />
                                <text x="170" y="116" text-anchor="middle" fill="#FFFFFF" font-size="14" font-weight="900">"m"</text>
                                <line x1="170" y1="84" x2="170" y2="48" stroke="#7C5CFF" stroke-width="3" marker-end="url(#arr-purple)" />
                                <text x="178" y="56" fill="#7C5CFF" font-size="11" font-weight="800">"N"</text>
                                <line x1="170" y1="138" x2="170" y2="174" stroke="#7C5CFF" stroke-width="3" marker-end="url(#arr-purple)" />
                                <text x="178" y="172" fill="#7C5CFF" font-size="11" font-weight="800">"mg"</text>
                                <line x1="140" y1="112" x2=format!("{fric_x2:.1}") y2="112" stroke="#FF5A5F" stroke-width="3.5" marker-end="url(#arr-coral)" />
                                <text x="90" y="102" fill="#FF5A5F" font-size="11" font-weight="800">"f = 6 N"</text>
                                {(applied > 0.2).then(|| view! {
                                    <line class="brilliant-flow-dash" x1="200" y1="112" x2=format!("{push_x2:.1}") y2="112" stroke="#FFB020" stroke-width="4" marker-end="url(#arr-amber)" />
                                })}
                                <text x="208" y="102" fill="#D98A00" font-size="11" font-weight="800">{format!("F = {applied:.0} N")}</text>
                                {(net_dir != 0.0).then(|| view! {
                                    <line x1="170" y1="24" x2=format!("{net_x2:.1}") y2="24" stroke=net_color stroke-width="4.5" stroke-linecap="round" marker-end=net_marker />
                                })}
                                <text x="170" y="14" text-anchor="middle" fill=net_color font-size="11" font-weight="900">
                                    {if net_dir == 0.0 { "Net = 0 N (Balanced)" } else { "Net Force (F_net)" }}
                                </text>
                            </svg>
                            <p class="brilliant-readout" data-testid="diagram-live-readout">{net_text}</p>
                        }.into_any()
                    }
                    DiagramKind::EnergyBalance => {
                        let custom_bars = bars.get_value();
                        if !custom_bars.is_empty() {
                            let n = custom_bars.len().max(1);
                            let slot = 260.0 / n as f64;
                            let bw = (slot * 0.6).min(48.0);
                            return view! {
                                <svg class="brilliant-svg" viewBox="0 0 340 190" role="img" aria-label="Dynamic comparison bar chart">
                                    <line class="brilliant-axis" x1="36" y1="152" x2="306" y2="152" />
                                    {custom_bars.into_iter().enumerate().map(|(i, b)| {
                                        let h = b.value_pct.clamp(4.0, 100.0) * 1.15;
                                        let x = 40.0 + i as f64 * slot + (slot - bw) * 0.5;
                                        let y = 152.0 - h;
                                        let col = if b.color.is_empty() { "#14B8A6".to_string() } else { b.color };
                                        let cx = x + bw * 0.5;
                                        view! {
                                            <rect x=format!("{x:.1}") y=format!("{y:.1}") width=format!("{bw:.1}") height=format!("{h:.1}") rx="6" fill=col.clone() />
                                            <text x=format!("{cx:.1}") y=format!("{:.1}", y - 6.0) text-anchor="middle" fill=col font-size="10.5" font-weight="900">{format!("{:.0}%", b.value_pct)}</text>
                                            <text x=format!("{cx:.1}") y="170" text-anchor="middle" class="brilliant-note-lbl">{b.label}</text>
                                        }
                                    }).collect_view()}
                                </svg>
                                <p class="brilliant-readout" data-testid="diagram-live-readout">"Dynamic bar comparison"</p>
                            }.into_any();
                        }

                        let angle = slider_val.get();
                        let rad = angle.to_radians();
                        let pe_pct = ((1.0 - rad.cos()) / (1.0 - 80.0_f64.to_radians().cos()) * 100.0)
                            .clamp(12.0, 96.0);
                        let ke_pct = (100.0 - pe_pct).max(4.0);
                        let pe_h = pe_pct * 1.1;
                        let ke_h = ke_pct * 1.1;
                        let pe_y = 152.0 - pe_h;
                        let ke_y = 152.0 - ke_h;
                        let bob_x = 96.0 + rad.sin() * 78.0;
                        let bob_y = 32.0 + rad.cos() * 78.0;
                        let readout = format!("Angle {angle:.0}° · PE {pe_pct:.0}% + KE {ke_pct:.0}% = 100%");
                        view! {
                            <svg class="brilliant-svg" viewBox="0 0 340 190" role="img" aria-label="Interactive pendulum energy conservation diagram">
                                <line class="brilliant-axis" x1="56" y1="30" x2="136" y2="30" stroke-width="4" />
                                <path d="M 30 92 Q 96 138 162 92" fill="none" stroke="#CBD5E1" stroke-dasharray="4 4" stroke-width="1.6" />
                                <g class="brilliant-pendulum" style="transform-origin: 96px 32px;">
                                    <line x1="96" y1="32" x2=format!("{bob_x:.1}") y2=format!("{bob_y:.1}") stroke="#2E2A5A" stroke-width="2.6" />
                                    <circle cx=format!("{bob_x:.1}") cy=format!("{bob_y:.1}") r="12" fill="#14B8A6" stroke="#0E8C7E" stroke-width="2.5" />
                                    <circle cx=format!("{bob_x:.1}") cy=format!("{bob_y:.1}") r="4" fill="#FFFFFF" opacity="0.6" />
                                </g>
                                <circle cx="96" cy="32" r="4.5" fill="#FFB020" stroke="#2E2A5A" stroke-width="1.8" />
                                <text x="96" y="172" text-anchor="middle" class="brilliant-note-lbl">"Release height"</text>
                                <line class="brilliant-axis" x1="204" y1="152" x2="316" y2="152" />
                                <rect x="218" y=format!("{pe_y:.1}") width="34" height=format!("{pe_h:.1}") rx="6" fill="#FFB020" />
                                <text x="235" y="170" text-anchor="middle" fill="#D98A00" font-size="11" font-weight="900">"PE"</text>
                                <rect x="270" y=format!("{ke_y:.1}") width="34" height=format!("{ke_h:.1}") rx="6" fill="#14B8A6" />
                                <text x="287" y="170" text-anchor="middle" fill="#0E8C7E" font-size="11" font-weight="900">"KE"</text>
                                <text x="260" y="26" text-anchor="middle" class="brilliant-note-lbl">"PE + KE = 100%"</text>
                            </svg>
                            <p class="brilliant-readout" data-testid="diagram-live-readout">{readout}</p>
                        }.into_any()
                    }
                    DiagramKind::ConceptFlow => {
                        view! {
                            <ol class="concept-sequence" data-testid="concept-sequence">
                                {nodes.get_value().into_iter().enumerate().map(|(i,node)|view!{
                                    <li style=format!("animation-delay:{}ms",i.min(6)*110)>
                                        <span aria-hidden="true">{i+1}</span>
                                        <div><strong>{node.label}</strong><p>{node.detail}</p></div>
                                    </li>
                                }).collect_view()}
                            </ol>
                        }.into_any()
                    }
                }}
            </div>

            {(kind==DiagramKind::FunctionGraph).then(||view!{
                <div class="probe-row">
                    <label>"Trace the curve"
                    <input type="range" min="0" max="100" step="1" data-testid="plot-probe"
                        prop:value=move || (probe.get()*100.).to_string()
                        on:input=move |e|probe.set(event_target_value(&e).parse::<f64>().unwrap_or(50.)/100.) />
                    </label>
                    <button type="button" on:click=move |_|{probe.set(0.5);slider_val.set(initial);}>"Reset"</button>
                </div>
            })}
            {(circle && kind != DiagramKind::ConceptFlow).then(||view!{
                <div class="circle-lab">
                    <svg viewBox="0 0 340 142" role="img" aria-label="Circle and its unrolled circumference">
                        <circle cx="73" cy="70" r=move || radius.get()*10. fill="#15b8a620" stroke="#14b8a6" stroke-width="3"/>
                        <path d=move ||format!("M{} 70 H{}",73.-radius.get()*10.,73.+radius.get()*10.) stroke="#ec9a24" stroke-width="3"/>
                        <circle cx="73" cy="70" r="3" fill="currentColor"/>
                        <text x="146" y="34" class="plot-tick">"Diameter"</text>
                        <path d=move ||format!("M146 46 h{}",radius.get()*10.) stroke="#ec9a24" stroke-width="5" stroke-linecap="round"/>
                        <text x="146" y="79" class="plot-tick">"Unrolled circumference"</text>
                        <path d=move ||format!("M146 91 h{}",radius.get()*10.*std::f64::consts::PI) stroke="#14b8a6" stroke-width="5" stroke-linecap="round"/>
                        {(1..=3).map(|k|view!{<path d=move||format!("M{} 85 v12",146.+radius.get()*10.*k as f64) stroke="currentColor"/>}).collect_view()}
                        <text x="146" y="116" class="plot-tick">{move ||format!("{:.2} ÷ {:.1} ≈ 3.14",2.*radius.get()*std::f64::consts::PI,2.*radius.get())}</text>
                    </svg>
                    <label>{move ||format!("Radius  {:.1}",radius.get())}
                    <input type="range" min="1" max="5.5" step="0.1" prop:value=move||radius.get().to_string() on:input=move |e|radius.set(event_target_value(&e).parse().unwrap_or(3.)) /></label>
                </div>
            })}
            {diagram.slider_label.filter(|_|kind != DiagramKind::ConceptFlow).map(|lbl| {
                let unit = slider_unit.get_value();
                view! {
                    <div class="brilliant-slider-box">
                        <div class="brilliant-slider-head">
                            <span>{lbl}</span>
                            <span class="brilliant-slider-val">
                                {move || format!("{:.1}{}", slider_val.get(), unit)}
                            </span>
                        </div>
                        <input
                            type="range"
                            class="brilliant-slider"
                            data-testid="diagram-slider"
                            min=diagram.slider_min.to_string()
                            max=diagram.slider_max.to_string()
                            step=diagram.slider_step.to_string()
                            prop:value=move || slider_val.get().to_string()
                            on:input=move |ev| {
                                if let Ok(v) = event_target_value(&ev).parse::<f64>() {
                                    slider_val.set(v);
                                }
                            }
                        />
                    </div>
                }
            })}

            {(step_count > 0 && kind != DiagramKind::ConceptFlow).then(|| view! {
                <div class="brilliant-steps">
                    <div class="brilliant-step-tabs" role="tablist" aria-label="Diagram walkthrough steps">
                        {(0..step_count)
                            .map(|i| {
                                view! {
                                    <button
                                        type="button"
                                        role="tab"
                                        class=move || {
                                            if active_step.get().min(step_count.saturating_sub(1)) == i {
                                                "brilliant-step-btn brilliant-step-active"
                                            } else {
                                                "brilliant-step-btn"
                                            }
                                        }
                                        data-testid=format!("diagram-step-{i}")
                                        aria-selected=move || (active_step.get().min(step_count.saturating_sub(1)) == i).to_string()
                                        on:click=move |_| active_step.set(i)
                                    >
                                        {format!("Step {}", i + 1)}
                                    </button>
                                }
                            })
                            .collect_view()}
                    </div>
                    {move || {
                        let i = active_step.get().min(step_count.saturating_sub(1));
                        steps.with_value(|s| s.get(i).cloned()).map(|st| view! {
                            <div class="brilliant-step-copy">
                                <p class="brilliant-step-title">{st.title}</p>
                                <p class="brilliant-step-caption">{st.caption}</p>
                            </div>
                        })
                    }}
                </div>
            })}

            <p class="brilliant-takeaway">{diagram.takeaway}</p>
            <Illustration subject=subject/>
        </div>
    }
}

#[wasm_bindgen::prelude::wasm_bindgen(inline_js = r#"
export async function render_illustration(url, subject, cb) {
  try {
    const response=await fetch(url,{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify(subject)});
    if (!response.ok || response.headers.get("content-type")!=="image/png") throw Error();
    const reader=new FileReader();
    reader.onload=()=>cb(reader.result);
    reader.onerror=()=>cb("");
    reader.readAsDataURL(await response.blob());
  } catch { cb(""); }
}
"#)]
extern "C" {
    fn render_illustration(
        url: &str,
        subject: &str,
        cb: &wasm_bindgen::closure::Closure<dyn FnMut(String)>,
    );
}

#[component]
fn Illustration(subject: String) -> impl IntoView {
    use wasm_bindgen::closure::Closure;
    let available = RwSignal::new(false);
    let url = crate::state::resolve_api_url("/api/illustrations");
    let cb = Closure::once(move |ok: bool, _status: u16, body: String| {
        available.try_set(ok && body == "true");
    });
    crate::state::lore_fetch_json(&url, "GET", "", 3000, &cb);
    cb.forget();
    let busy = RwSignal::new(false);
    let result = RwSignal::new(None::<String>);
    let alt = subject.clone();
    let click = move |_| {
        busy.set(true);
        let cb = Closure::once(move |value: String| {
            busy.try_set(false);
            result.try_set(Some(value));
        });
        render_illustration(&url, &subject, &cb);
        cb.forget();
    };
    view! {
        <div hidden=move || !available.get()>
            <button type="button" class="btn btn-ghost" disabled=move ||busy.get() on:click=click>
                {move ||if busy.get(){"Drawing…"}else{"Illustrate with ComfyUI"}}
            </button>
            {move ||result.get().map(|src|if src.is_empty(){
                view!{<p>"Illustration unavailable or busy. Try again later."</p>}.into_any()
            }else{
                view!{<figure><img style="max-width:100%" src=src alt=alt.clone()/><figcaption>"AI illustration · use the interactive diagram for exact values."</figcaption></figure>}.into_any()
            })}
        </div>
    }
}
