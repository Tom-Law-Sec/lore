//! Local-first source ingestion, chunking, SHA-256 hashing, and domain allowlist
//! (LORE-BUILD.md §9.2).

use lore_core::TrustTier;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// One cleaned, hashed chunk retrieved from an approved source.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct SourceChunk {
    pub id: String,
    pub url: String,
    pub title: String,
    pub licence: String,
    pub fetched_at: String,
    pub content_hash: String,
    pub trust_tier: TrustTier,
    pub text: String,
}

/// Compute lowercase hex SHA-256 digest of text content.
pub fn compute_content_hash(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    hex::encode(hasher.finalize())
}

/// Per-domain allowlist enforced before any live web fetch via Vane / SearXNG.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct DomainAllowlist {
    domains: Vec<String>,
}

impl DomainAllowlist {
    pub fn new(domains: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            domains: domains
                .into_iter()
                .map(|d| d.into().trim().to_lowercase())
                .collect(),
        }
    }

    /// Default vetted allowlist for Japanese, Rust, and Wireshark / Cyber tracks.
    pub fn default_vetted() -> Self {
        Self::new([
            "doc.rust-lang.org",
            "docs.rs",
            "www.wireshark.org",
            "wiki.wireshark.org",
            "www.edrdg.org",
            "guidetojapanese.org",
            "tatoeba.org",
            "owasp.org",
            "attack.mitre.org",
            "cwe.mitre.org",
            "developer.mozilla.org",
            "en.wikipedia.org",
        ])
    }

    /// Returns `true` only if `url` is `https://` on an exact allowlisted domain or subdomain.
    pub fn allows(&self, url: &str) -> bool {
        let lower = url.trim().to_lowercase();
        let Some(rest) = lower.strip_prefix("https://") else {
            return false;
        };
        let host = rest.split(['/', '?', '#', ':']).next().unwrap_or("");
        if host.is_empty() {
            return false;
        }
        self.domains
            .iter()
            .any(|allowed| host == allowed || host.ends_with(&format!(".{allowed}")))
    }
}

/// Metadata shared by all chunks produced from a single source document.
#[derive(Clone, Debug)]
pub struct SourceMeta<'a> {
    pub prefix: &'a str,
    pub url: &'a str,
    pub title: &'a str,
    pub licence: &'a str,
    pub fetched_at: &'a str,
    pub trust_tier: TrustTier,
}

/// Split a cleaned source document into deterministic, hashed chunks.
pub fn chunk_document(meta: &SourceMeta<'_>, text: &str, max_chars: usize) -> Vec<SourceChunk> {
    let limit = max_chars.max(40);
    let mut chunks = Vec::new();
    let mut buf = String::new();

    for paragraph in text.split("\n\n").map(str::trim).filter(|p| !p.is_empty()) {
        if !buf.is_empty() && buf.chars().count() + paragraph.chars().count() + 2 > limit {
            let chunk_text = std::mem::take(&mut buf);
            let idx = chunks.len() + 1;
            chunks.push(SourceChunk {
                id: format!("{}-{idx}", meta.prefix),
                url: meta.url.to_string(),
                title: meta.title.to_string(),
                licence: meta.licence.to_string(),
                fetched_at: meta.fetched_at.to_string(),
                content_hash: compute_content_hash(&chunk_text),
                trust_tier: meta.trust_tier,
                text: chunk_text,
            });
        }
        if !buf.is_empty() {
            buf.push_str("\n\n");
        }
        buf.push_str(paragraph);
    }

    if !buf.is_empty() {
        let idx = chunks.len() + 1;
        chunks.push(SourceChunk {
            id: format!("{}-{idx}", meta.prefix),
            url: meta.url.to_string(),
            title: meta.title.to_string(),
            licence: meta.licence.to_string(),
            fetched_at: meta.fetched_at.to_string(),
            content_hash: compute_content_hash(&buf),
            trust_tier: meta.trust_tier,
            text: buf,
        });
    }

    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowlist_permits_vetted_https_and_blocks_others() {
        let list = DomainAllowlist::default_vetted();
        assert!(list.allows("https://doc.rust-lang.org/book/ch04-01-what-is-ownership.html"));
        assert!(list.allows("https://www.wireshark.org/docs/wsug_html_chunked/"));
        assert!(list.allows("https://sub.owasp.org/cheatsheet"));
        // Reject HTTP downgrade, unknown domain, and deceptive suffix.
        assert!(!list.allows("http://doc.rust-lang.org/book/"));
        assert!(!list.allows("https://evil-example.com/fake"));
        assert!(!list.allows("https://notrust-lang.org/fake"));
    }

    #[test]
    fn chunker_produces_deterministic_sha256_chunks() {
        let doc = "First paragraph about ownership.\n\nSecond paragraph about borrowing.\n\nThird paragraph about lifetimes.";
        let meta = SourceMeta {
            prefix: "rust",
            url: "https://doc.rust-lang.org/book/",
            title: "The Rust Book",
            licence: "Apache-2.0 OR MIT",
            fetched_at: "2026-12-20",
            trust_tier: TrustTier::Official,
        };
        let chunks = chunk_document(&meta, doc, 55);
        assert!(chunks.len() >= 2);
        assert_eq!(chunks[0].id, "rust-1");
        assert_eq!(chunks[0].content_hash.len(), 64);
        assert_eq!(
            chunks[0].content_hash,
            compute_content_hash(&chunks[0].text)
        );
    }
}
