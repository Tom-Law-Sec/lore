//! File-format inspector registry & practical submission reviewer (`lore-core`).
//!
//! Security invariant: unvetted reader plugins are NEVER installed automatically.
//! Unknown formats are safely flagged for owner approval (`vetted_plugin: false`).

use serde::{Deserialize, Serialize};

/// Metadata describing a vetted format reader plugin for practical submissions.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct FileInspectorSpec {
    pub extension: String,
    pub category: String,
    pub reader_plugin: String,
    pub vetted: bool,
    pub description: String,
}

/// Built-in registry of vetted file-format inspectors across programming,
/// networking/cyber, engineering/CAD, game dev, documents, and music.
pub fn vetted_inspector_registry() -> Vec<FileInspectorSpec> {
    let spec = |ext: &str, cat: &str, plugin: &str, desc: &str| FileInspectorSpec {
        extension: ext.to_string(),
        category: cat.to_string(),
        reader_plugin: plugin.to_string(),
        vetted: true,
        description: desc.to_string(),
    };
    vec![
        spec(
            "rs",
            "Programming",
            "rustc + clippy",
            "Rust source & borrow-checker lints",
        ),
        spec(
            "cpp",
            "Programming",
            "clang++ + cppcheck",
            "C++ source, headers & UB checks",
        ),
        spec(
            "c",
            "Programming",
            "clang++ + cppcheck",
            "C source & memory-safety checks",
        ),
        spec(
            "h",
            "Programming",
            "clang++ + cppcheck",
            "C/C++ header declarations",
        ),
        spec(
            "py",
            "Programming",
            "python3 + ruff",
            "Python script & style/logic checks",
        ),
        spec(
            "js",
            "Programming",
            "node + eslint",
            "JavaScript source & lint checks",
        ),
        spec(
            "ts",
            "Programming",
            "node + eslint",
            "TypeScript source & type checks",
        ),
        spec(
            "pcap",
            "Cyber / Network",
            "tshark + pcap-parser",
            "Packet capture header & filter inspection",
        ),
        spec(
            "pcapng",
            "Cyber / Network",
            "tshark + pcap-parser",
            "Next-gen packet capture inspection",
        ),
        spec(
            "stl",
            "Engineering / CAD",
            "cad-mesh-inspector",
            "3D mesh triangles & manifold check",
        ),
        spec(
            "obj",
            "Engineering / CAD",
            "cad-mesh-inspector",
            "Wavefront 3D geometry inspection",
        ),
        spec(
            "step",
            "Engineering / CAD",
            "cad-mesh-inspector",
            "ISO 10303 CAD assembly metadata",
        ),
        spec(
            "kicad_pcb",
            "Engineering / CAD",
            "cad-mesh-inspector",
            "KiCad PCB layout inspection",
        ),
        spec(
            "gd",
            "Game Dev",
            "gamedev-asset-inspector",
            "Godot GDScript static review",
        ),
        spec(
            "tscn",
            "Game Dev",
            "gamedev-asset-inspector",
            "Godot scene tree inspection",
        ),
        spec(
            "cs",
            "Game Dev",
            "gamedev-asset-inspector",
            "C# / Unity / Godot script review",
        ),
        spec(
            "glb",
            "Game Dev",
            "gamedev-asset-inspector",
            "Binary glTF 3D asset header check",
        ),
        spec(
            "gltf",
            "Game Dev",
            "gamedev-asset-inspector",
            "glTF JSON scene/mesh inspection",
        ),
        spec(
            "pdf",
            "Documents",
            "doc-text-inspector",
            "PDF header & text extraction",
        ),
        spec(
            "md",
            "Documents",
            "doc-text-inspector",
            "Markdown notes & headings check",
        ),
        spec(
            "json",
            "Documents",
            "doc-text-inspector",
            "JSON structure validation",
        ),
        spec(
            "toml",
            "Documents",
            "doc-text-inspector",
            "TOML config validation",
        ),
        spec(
            "yaml",
            "Documents",
            "doc-text-inspector",
            "YAML config validation",
        ),
        spec(
            "csv",
            "Documents",
            "doc-text-inspector",
            "Tabular dataset schema check",
        ),
        spec(
            "mid",
            "Music",
            "musicxml-inspector",
            "MIDI event track metadata",
        ),
        spec(
            "musicxml",
            "Music",
            "musicxml-inspector",
            "Sheet-music notation XML",
        ),
    ]
}

/// Suggest which vetted file-format inspectors are relevant for a course topic.
pub fn required_inspectors_for_topic(topic: &str) -> Vec<FileInspectorSpec> {
    let lower = topic.to_lowercase();
    let all = vetted_inspector_registry();
    let exts: Vec<&str> = if lower.contains("rust") {
        vec!["rs", "toml", "md"]
    } else if lower.contains("c++") || lower.contains("cpp") {
        vec!["cpp", "h", "md"]
    } else if lower.contains("python") {
        vec!["py", "csv", "json"]
    } else if lower.contains("javascript") || lower.contains("typescript") || lower.contains("web")
    {
        vec!["js", "ts", "json"]
    } else if lower.contains("wireshark")
        || lower.contains("pcap")
        || lower.contains("nmap")
        || lower.contains("cyber")
        || lower.contains("network")
        || lower.contains("active directory")
    {
        vec!["pcap", "pcapng", "json"]
    } else if lower.contains("cad")
        || lower.contains("3d")
        || lower.contains("pcb")
        || lower.contains("engineer")
        || lower.contains("kicad")
    {
        vec!["stl", "step", "kicad_pcb"]
    } else if lower.contains("game") || lower.contains("godot") || lower.contains("unity") {
        vec!["gd", "tscn", "cs", "glb"]
    } else if lower.contains("music") || lower.contains("piano") || lower.contains("guitar") {
        vec!["mid", "musicxml", "pdf"]
    } else {
        vec!["md", "pdf", "json"]
    };

    all.into_iter()
        .filter(|s| exts.contains(&s.extension.as_str()))
        .collect()
}

/// Detect `(detected_format, inspector_plugin, vetted)` using binary magic bytes
/// first, then file extension. Unknown formats are flagged as unvetted (never
/// auto-installing arbitrary plugins).
pub fn detect_file_inspector(filename: &str, header_bytes: &[u8]) -> (String, String, bool) {
    if header_bytes.len() >= 4 {
        let h = &header_bytes[..4];
        if h == [0xd4, 0xc3, 0xb2, 0xa1] || h == [0xa1, 0xb2, 0xc3, 0xd4] {
            return ("PCAP capture".into(), "tshark + pcap-parser".into(), true);
        }
        if h == [0x0a, 0x0d, 0x0d, 0x0a] {
            return ("PCAPNG capture".into(), "tshark + pcap-parser".into(), true);
        }
        if h == b"%PDF" {
            return ("PDF document".into(), "doc-text-inspector".into(), true);
        }
        if h == b"glTF" {
            return (
                "Binary glTF (.glb)".into(),
                "gamedev-asset-inspector".into(),
                true,
            );
        }
    }
    if header_bytes.len() >= 6 && header_bytes[..6].eq_ignore_ascii_case(b"solid ") {
        return ("ASCII STL mesh".into(), "cad-mesh-inspector".into(), true);
    }

    let ext = filename
        .rsplit('.')
        .next()
        .filter(|_| filename.contains('.'))
        .map(|s| s.to_lowercase())
        .unwrap_or_default();

    for spec in vetted_inspector_registry() {
        if spec.extension == ext {
            return (
                format!(".{} ({})", spec.extension, spec.category),
                spec.reader_plugin,
                spec.vetted,
            );
        }
    }

    let label = if ext.is_empty() {
        "Unknown binary/text".to_string()
    } else {
        format!("Unrecognised (.{ext})")
    };
    (label, "Pending owner plugin approval".into(), false)
}

/// Structured result of inspecting a learner's uploaded practical submission.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SubmissionReview {
    pub filename: String,
    pub detected_format: String,
    pub inspector_tool: String,
    pub vetted_plugin: bool,
    pub score_pct: u32,
    pub passed: bool,
    pub strengths: Vec<String>,
    pub best_practice_notes: Vec<String>,
    pub next_steps: Vec<String>,
    #[serde(default)]
    pub compiler_tool: Option<String>,
    #[serde(default)]
    pub compiler_passed: Option<bool>,
    #[serde(default)]
    pub compiler_output: Option<String>,
}

/// Run deterministic static best-practice checks locally (without executing
/// untrusted code or installing arbitrary plugins).
pub fn review_submission_locally(
    filename: &str,
    text_preview: &str,
    header_bytes: &[u8],
    topic: &str,
) -> SubmissionReview {
    let (detected_format, inspector_tool, vetted_plugin) =
        detect_file_inspector(filename, header_bytes);
    let mut strengths = Vec::new();
    let mut notes = Vec::new();
    let mut next_steps = Vec::new();
    let mut score: i32 = 85;

    let ext = filename.rsplit('.').next().unwrap_or("").to_lowercase();

    if !vetted_plugin {
        score = 50;
        notes.push(format!(
            "Format '{detected_format}' has no vetted reader plugin yet. Request owner approval before installing a parser."
        ));
        next_steps
            .push("Export a text/JSON/PDF summary or approve a vetted reader in lore-api.".into());
    } else {
        strengths.push(format!(
            "Detected {detected_format}; matched vetted inspector '{inspector_tool}'."
        ));
        let line_count = text_preview.lines().count();
        if line_count > 0 {
            strengths.push(format!("Read {line_count} line(s) for static review."));
        }

        match ext.as_str() {
            "rs" => {
                if text_preview.contains("#[test]") {
                    strengths.push("Includes unit test coverage (`#[test]`).".into());
                    score += 10;
                } else {
                    notes.push("Add at least one `#[test]` verifying edge cases.".into());
                    score -= 10;
                }
                if text_preview.contains(".unwrap()") {
                    notes.push("Avoid `.unwrap()` in non-test code — propagate errors with `?` or handle `Option`/`Result`.".into());
                    score -= 10;
                }
                if text_preview.contains("unsafe ") {
                    notes.push(
                        "Justify any `unsafe` block with a `// SAFETY:` invariant comment.".into(),
                    );
                    score -= 5;
                }
                next_steps.push("Run `cargo clippy -- -D warnings` inside the sandbox.".into());
            }
            "cpp" | "c" | "h" => {
                if text_preview.contains("using namespace std;") {
                    notes.push("Avoid `using namespace std;` in headers/shared code; qualify `std::` explicitly.".into());
                    score -= 10;
                }
                if text_preview.contains("std::unique_ptr") || text_preview.contains("std::vector")
                {
                    strengths.push(
                        "Uses modern RAII / smart containers (`std::vector` / `std::unique_ptr`)."
                            .into(),
                    );
                    score += 10;
                }
                if text_preview.contains("new ") && !text_preview.contains("unique_ptr") {
                    notes.push(
                        "Prefer `std::make_unique` / RAII over raw `new` to prevent leaks.".into(),
                    );
                    score -= 10;
                }
                next_steps.push("Compile with `-Wall -Wextra -Wpedantic`.".into());
            }
            "py" => {
                if text_preview.contains("except:") {
                    notes.push("Avoid bare `except:` — catch specific exception types.".into());
                    score -= 10;
                }
                if text_preview.contains("def ") && text_preview.contains("->") {
                    strengths.push("Uses type annotations on functions.".into());
                    score += 8;
                }
                next_steps.push("Run `ruff check` and add pytest assertions.".into());
            }
            "js" | "ts" => {
                if text_preview.contains("var ") {
                    notes.push("Prefer `const` / `let` over `var` for block scoping.".into());
                    score -= 8;
                }
                if text_preview.contains("== ") && !text_preview.contains("=== ") {
                    notes.push("Use strict equality (`===`) to avoid coercion bugs.".into());
                    score -= 8;
                }
                next_steps.push("Check edge cases with unit tests before submitting.".into());
            }
            _ if detected_format.contains("PCAP") => {
                strengths
                    .push("Valid binary capture magic header verified before inspection.".into());
                next_steps.push(
                    "Inspect with `tshark -r <file> -Y \"tcp.port == 80\"` in the lab terminal."
                        .into(),
                );
            }
            _ if detected_format.contains("STL") || detected_format.contains("CAD") => {
                strengths.push(
                    "CAD/mesh format verified safely without executing embedded scripts.".into(),
                );
                next_steps.push("Verify manifold geometry, units, and wall thickness.".into());
            }
            _ => {
                next_steps.push(format!(
                    "Connect lore-api with your AI provider for deeper review tailored to '{topic}'."
                ));
            }
        }
    }

    if notes.is_empty() {
        notes.push("No obvious static best-practice issues detected in preview.".into());
    }
    let final_score = score.clamp(0, 100) as u32;
    SubmissionReview {
        filename: filename.to_string(),
        detected_format,
        inspector_tool,
        vetted_plugin,
        score_pct: final_score,
        passed: vetted_plugin && final_score >= 70,
        strengths,
        best_practice_notes: notes,
        next_steps,
        compiler_tool: None,
        compiler_passed: None,
        compiler_output: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_rust_binary_pcap_stl_and_unknown_formats() {
        let (fmt, tool, vetted) = detect_file_inspector("main.rs", b"fn main() {}");
        assert!(vetted);
        assert!(fmt.contains(".rs"));
        assert!(tool.contains("clippy"));

        let (pfmt, ptool, pvetted) =
            detect_file_inspector("capture.bin", &[0xd4, 0xc3, 0xb2, 0xa1, 0x02, 0x00]);
        assert!(pvetted);
        assert_eq!(pfmt, "PCAP capture");
        assert!(ptool.contains("tshark"));

        let (sfmt, _, svetted) = detect_file_inspector("bracket.stl", b"solid bracket");
        assert!(svetted);
        assert!(sfmt.contains("STL"));

        let (_, utool, uvetted) = detect_file_inspector("mystery.xyz99", b"data");
        assert!(!uvetted);
        assert!(utool.contains("owner plugin approval"));
    }

    #[test]
    fn review_catches_rust_and_cpp_best_practice_issues() {
        let rust = review_submission_locally(
            "lib.rs",
            "pub fn f(x: Option<i32>) -> i32 { x.unwrap() }",
            b"pub fn",
            "Rust ownership",
        );
        assert!(rust.vetted_plugin);
        assert!(
            rust.best_practice_notes
                .iter()
                .any(|n| n.contains("unwrap"))
        );

        let cpp = review_submission_locally(
            "main.cpp",
            "using namespace std;\nint* p = new int(5);",
            b"using ",
            "C++",
        );
        assert!(
            cpp.best_practice_notes
                .iter()
                .any(|n| n.contains("namespace std"))
        );
        assert!(cpp.best_practice_notes.iter().any(|n| n.contains("RAII")));
    }

    #[test]
    fn required_inspectors_match_topic() {
        let rs = required_inspectors_for_topic("Rust ownership");
        assert!(rs.iter().any(|s| s.extension == "rs"));
        let cad = required_inspectors_for_topic("3D CAD engineering");
        assert!(cad.iter().any(|s| s.extension == "stl"));
    }
}
