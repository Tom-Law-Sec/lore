//! Same-origin adapter to the local NewPipe player. Never accept arbitrary upstream URLs.
use axum::{
    body::Body,
    extract::Path,
    http::{HeaderMap, StatusCode, header},
    response::Response,
};
use std::time::Duration;

fn valid(id: &str, part: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        && matches!(part, "clip.mpd" | "audio.mp4" | "video.mp4")
}

pub async fn media(
    Path((id, part)): Path<(String, String)>,
    headers: HeaderMap,
) -> Result<Response, StatusCode> {
    if !valid(&id, &part) {
        return Err(StatusCode::BAD_REQUEST);
    }
    let client = reqwest::Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(50))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let mut request = client.get(format!("http://127.0.0.1:18880/{id}/{part}"));
    if let Some(range) = headers.get(header::RANGE) {
        request = request.header(header::RANGE, range);
    }
    let mut reply = request
        .send()
        .await
        .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)?;
    if !reply.status().is_success() {
        return Err(reply.status());
    }
    let mut response = Response::builder()
        .status(reply.status())
        .header(header::CACHE_CONTROL, "private, no-store");
    for key in [
        header::CONTENT_TYPE,
        header::CONTENT_RANGE,
        header::ACCEPT_RANGES,
    ] {
        if let Some(v) = reply.headers().get(&key) {
            response = response.header(key, v);
        }
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = reply.chunk().await.map_err(|_| StatusCode::BAD_GATEWAY)? {
        if bytes.len() + chunk.len() > 8 * 1024 * 1024 {
            return Err(StatusCode::BAD_GATEWAY);
        }
        bytes.extend_from_slice(&chunk);
    }
    response
        .body(Body::from(bytes))
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)
}

#[test]
fn restrict_newpipe_targets() {
    assert!(valid("abcdefghijk", "clip.mpd"));
    assert!(!valid("abcdefghijk", "other"));
    assert!(!valid("../abcdefgh", "video.mp4"));
}
