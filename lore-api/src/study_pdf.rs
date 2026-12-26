//! Convert a learner-selected handout to editable text. No filenames, stored
//! copies, remote conversion or fallback to an unsandboxed parser.

use axum::{Json, body::Bytes, extract::rejection::BytesRejection, http::StatusCode};
use serde_json::{Value, json};
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
    sync::Semaphore,
    time::timeout,
};

const MAX_FILE: usize = 8 * 1024 * 1024;
const MAX_TEXT: usize = 128 * 1024;
const PDFTOTEXT: &str = "/usr/bin/pdftotext";
const PRLIMIT: &str = "/usr/bin/prlimit";
const BWRAP: &str = "/usr/bin/bwrap";
static IMPORTS: Semaphore = Semaphore::const_new(2);
type Failure = (StatusCode, Json<Value>);

fn error(status: StatusCode, message: &str) -> Failure {
    (status, Json(json!({ "error": message })))
}

fn unavailable() -> Failure {
    error(
        StatusCode::SERVICE_UNAVAILABLE,
        "PDF import needs bubblewrap with user namespaces, prlimit and poppler-utils on the server. You can paste text instead.",
    )
}

fn unreadable() -> Failure {
    error(
        StatusCode::UNPROCESSABLE_ENTITY,
        "Could not read this PDF. Check that it opens without a password, or paste your notes.",
    )
}

fn parser() -> Command {
    let mut cmd = Command::new(BWRAP);
    cmd.env_clear()
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .args([
            "--unshare-all",
            "--unshare-user",
            "--disable-userns",
            "--die-with-parent",
            "--new-session",
            "--clearenv",
            "--ro-bind",
            PDFTOTEXT,
            PDFTOTEXT,
            "--ro-bind",
            PRLIMIT,
            PRLIMIT,
        ]);
    // Install just the runtime and optional character maps. No /home, /etc,
    // /proc, workspace, host tmp or writable volume is mounted.
    for path in [
        "/lib",
        "/lib64",
        "/usr/lib",
        "/usr/lib64",
        "/usr/share/poppler",
    ] {
        if Path::new(path).is_dir() {
            cmd.args(["--ro-bind", path, path]);
        }
    }
    cmd.args([
        "--chdir",
        "/",
        "--remount-ro",
        "/",
        "--",
        PRLIMIT,
        "--core=0",
        "--fsize=0",
        "--nproc=1",
        "--nofile=64",
        "--as=402653184",
        "--cpu=5",
        "--",
        PDFTOTEXT,
    ]);
    cmd
}

fn preview(mut raw: Vec<u8>) -> Result<Json<Value>, Failure> {
    let truncated = raw.len() > MAX_TEXT;
    if truncated {
        raw.truncate(MAX_TEXT);
        // A byte cap can fall inside the last UTF-8 character.
        if let Err(e) = std::str::from_utf8(&raw)
            && e.error_len().is_none()
        {
            raw.truncate(e.valid_up_to());
        }
    }
    let mut text = String::from_utf8(raw).map_err(|_| unreadable())?;
    text.retain(|c| !c.is_control() || matches!(c, '\n' | '\t'));
    let text = text.trim();
    if text.is_empty() {
        return Err(error(
            StatusCode::UNPROCESSABLE_ENTITY,
            "No readable text found. For a scan, run text recognition (OCR) first or paste your notes.",
        ));
    }
    Ok(Json(json!({ "text": text, "truncated": truncated })))
}

/// POST /api/study/pdf with raw PDF bytes. The route also sets DefaultBodyLimit.
pub async fn extract(body: Result<Bytes, BytesRejection>) -> Result<Json<Value>, Failure> {
    let too_large = || error(StatusCode::PAYLOAD_TOO_LARGE, "Choose a PDF up to 8 MiB.");
    let data = body.map_err(|e| {
        if e.status() == StatusCode::PAYLOAD_TOO_LARGE {
            too_large()
        } else {
            error(
                StatusCode::BAD_REQUEST,
                "Could not read the upload. Try again.",
            )
        }
    })?;
    if data.len() > MAX_FILE {
        return Err(too_large());
    }
    if !data.starts_with(b"%PDF-") {
        return Err(error(
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "Choose a PDF file or paste text.",
        ));
    }
    let _slot = IMPORTS.try_acquire().map_err(|_| {
        error(
            StatusCode::TOO_MANY_REQUESTS,
            "PDF import is busy. Please try again shortly.",
        )
    })?;
    // A non-zero exit can mean either a locked handout or a disabled user
    // namespace. Check the sandbox without learner data before parsing.
    if !cfg!(target_os = "linux")
        || !matches!(
            timeout(Duration::from_secs(2), parser().arg("-v").status()).await,
            Ok(Ok(status)) if status.success()
        )
    {
        return Err(unavailable());
    }
    let mut child = parser()
        .args(["-enc", "UTF-8", "-eol", "unix", "-nopgbrk", "-", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| unavailable())?;
    let mut stdin = child.stdin.take().ok_or_else(unavailable)?;
    let stdout = child.stdout.take().ok_or_else(unavailable)?;
    let mut raw = Vec::with_capacity(MAX_TEXT + 1);
    let convert = async {
        let write = async move { stdin.write_all(&data).await };
        let read = async {
            stdout
                .take((MAX_TEXT + 1) as u64)
                .read_to_end(&mut raw)
                .await?;
            Ok::<_, std::io::Error>(())
        };
        tokio::try_join!(write, read).map_err(|_| unreadable())?;
        if raw.len() > MAX_TEXT {
            // Stop here even if the document has millions of remaining lines.
            let _ = child.kill().await;
        } else if !child.wait().await.map_err(|_| unavailable())?.success() {
            return Err(unreadable());
        }
        Ok(())
    };
    let result = timeout(Duration::from_secs(8), convert)
        .await
        .unwrap_or_else(|_| {
            Err(error(
                StatusCode::GATEWAY_TIMEOUT,
                "This PDF took too long to read. Try a smaller section.",
            ))
        });
    if let Err(failure) = result {
        let _ = child.kill().await;
        return Err(failure);
    }
    preview(raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn rejects_invalid_uploads_before_launch() {
        let invalid = extract(Ok(Bytes::from_static(b"not a PDF")))
            .await
            .unwrap_err();
        assert_eq!(invalid.0, StatusCode::UNSUPPORTED_MEDIA_TYPE);
        let large = extract(Ok(vec![0; MAX_FILE + 1].into())).await.unwrap_err();
        assert_eq!(large.0, StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[test]
    fn no_text_and_utf8_limit() {
        let scan = preview(b" \n\x0c\n".to_vec()).unwrap_err();
        assert_eq!(scan.0, StatusCode::UNPROCESSABLE_ENTITY);
        assert!(scan.1.0["error"].as_str().unwrap().contains("OCR"));
        let exact = preview(vec![b'a'; MAX_TEXT]).unwrap().0;
        assert_eq!(exact["truncated"], false);
        let mut sample = vec![b'a'; MAX_TEXT - 1];
        sample.extend_from_slice("あ".as_bytes());
        let clipped = preview(sample).unwrap().0;
        assert_eq!(clipped["truncated"], true);
        assert_eq!(clipped["text"].as_str().unwrap().len(), MAX_TEXT - 1);
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    #[ignore = "requires bubblewrap user namespaces, prlimit and poppler-utils"]
    async fn sandboxed_handout() {
        use std::fmt::Write;
        // Generate a single-page PDF entirely in memory using a built-in font.
        let stream = "BT /F1 14 Tf 50 700 Td (Practice handout) Tj ET";
        let mut pdf = String::from("%PDF-1.4\n");
        let mut offsets = String::new();
        for (i, body) in [
            "<< /Type /Catalog /Pages 2 0 R >>",
            "<< /Type /Pages /Kids [3 0 R] /Count 1 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 4 0 R >> >> /Contents 5 0 R >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
            &format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()),
        ].iter().enumerate() {
            writeln!(offsets, "{:010} 00000 n ", pdf.len()).unwrap();
            writeln!(pdf, "{} 0 obj\n{body}\nendobj", i + 1).unwrap();
        }
        let xref = pdf.len();
        writeln!(pdf, "xref\n0 6\n0000000000 65535 f \n{offsets}trailer\n<< /Size 6 /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF").unwrap();
        let result = extract(Ok(pdf.into())).await.unwrap().0;
        assert_eq!(result, json!({"text":"Practice handout","truncated":false}));
        assert_eq!(
            extract(Ok(Bytes::from_static(b"%PDF-1.4\ninvalid")))
                .await
                .unwrap_err()
                .0,
            StatusCode::UNPROCESSABLE_ENTITY
        );
    }
}
