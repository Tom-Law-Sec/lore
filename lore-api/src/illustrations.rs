//! Optional local ComfyUI illustrations. The server operator controls the graph.
use axum::{Json, http::StatusCode};
use serde_json::{Value, json};
use std::time::Duration;

fn workflow(subject: &str) -> Option<Value> {
    let bytes = std::fs::read(std::env::var("LORE_COMFY_WORKFLOW").ok()?).ok()?;
    let mut graph: Value = serde_json::from_slice(&bytes).ok()?;
    inject(&mut graph, subject).then_some(graph)
}

fn inject(graph: &mut Value, subject: &str) -> bool {
    let Some(nodes) = graph.as_object_mut() else {
        return false;
    };
    let mut found = false;
    for node in nodes.values_mut() {
        if node["class_type"] == "CLIPTextEncode" && node["inputs"]["text"] == "LORE_SUBJECT" {
            node["inputs"]["text"] = json!(format!(
                "Educational illustration, no text or labels: {subject}"
            ));
            found = true;
        }
    }
    found
}

const BASE: &str = "http://127.0.0.1:8188";
pub async fn available() -> Json<bool> {
    Json(
        workflow("").is_some()
            && tokio::time::timeout(
                Duration::from_secs(1),
                tokio::net::TcpStream::connect("127.0.0.1:8188"),
            )
            .await
            .is_ok_and(|r| r.is_ok()),
    )
}

pub async fn render(
    Json(subject): Json<String>,
) -> Result<([(&'static str, &'static str); 1], Vec<u8>), StatusCode> {
    if subject.is_empty() || subject.len() > 2000 {
        return Err(StatusCode::BAD_REQUEST);
    }
    let graph = workflow(&subject).ok_or(StatusCode::NOT_FOUND)?;
    static CPU_RENDER: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let lock = if std::env::var("LORE_COMFY_CPU").as_deref() == Ok("1") {
        &CPU_RENDER
    } else {
        &crate::ai_providers::LOCAL_INFERENCE
    };
    let _guard = lock.try_lock().map_err(|_| StatusCode::TOO_MANY_REQUESTS)?;
    tokio::time::timeout(Duration::from_secs(180), generate(graph))
        .await
        .ok()
        .flatten()
        .map(|bytes| ([("content-type", "image/png")], bytes))
        .ok_or(StatusCode::BAD_GATEWAY)
}

async fn generate(graph: Value) -> Option<Vec<u8>> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(10))
        .build()
        .ok()?;
    let created: Value = client
        .post(format!("{BASE}/prompt"))
        .json(&json!({"prompt":graph}))
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?
        .json()
        .await
        .ok()?;
    let id = created["prompt_id"].as_str()?;
    if !id.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return None;
    }
    loop {
        tokio::time::sleep(Duration::from_secs(1)).await;
        let history: Value = client
            .get(format!("{BASE}/history/{id}"))
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        if history[id].is_null() {
            continue;
        }
        let image = history[id]["outputs"]
            .as_object()?
            .values()
            .find_map(|node| {
                node["images"]
                    .as_array()?
                    .iter()
                    .find(|i| i["type"] == "output")
            })?;
        let mut response = client
            .get(format!("{BASE}/view"))
            .query(&[
                ("filename", image["filename"].as_str()?),
                ("subfolder", image["subfolder"].as_str().unwrap_or("")),
                ("type", "output"),
            ])
            .send()
            .await
            .ok()?
            .error_for_status()
            .ok()?;
        let mut data = Vec::new();
        while let Some(chunk) = response.chunk().await.ok()? {
            if data.len() + chunk.len() > 8 * 1024 * 1024 {
                return None;
            }
            data.extend_from_slice(&chunk);
        }
        return data.starts_with(b"\x89PNG\r\n\x1a\n").then_some(data);
    }
}

#[test]
fn illustration_only_changes_the_designated_text() {
    let mut v = json!({"1":{"class_type":"CLIPTextEncode","inputs":{"text":"LORE_SUBJECT"}},"2":{"class_type":"SaveImage","inputs":{"text":"LORE_SUBJECT"}}});
    assert!(inject(&mut v, "pine tree"));
    assert!(
        v["1"]["inputs"]["text"]
            .as_str()
            .unwrap()
            .ends_with("pine tree")
    );
    assert_eq!(v["2"]["inputs"]["text"], "LORE_SUBJECT");
    assert!(!inject(&mut v, "again"));
}
