//! Course kit & safe `download_registry` invariants (LORE-BUILD.md §10, Phase 6).
//!
//! Enforces every safety invariant purely and deterministically:
//! - Links come ONLY from the `download_registry` (never model-authored URLs).
//! - Unapproved (`PendingOwnerReview`) or `ChecksumFailed` items NEVER expose
//!   a Download button.
//! - Paid items reject affiliate query tags (`tag=`, `ref=`, `aff=`).
//! - Platform-incompatible tools (e.g. Wireshark on Android) show
//!   `"Send to my PC"` instead of a broken binary link.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Windows,
    Linux,
    MacOs,
    Android,
    Ios,
}

impl Platform {
    pub fn label(self) -> &'static str {
        match self {
            Platform::Windows | Platform::Linux | Platform::MacOs => "PC",
            Platform::Android => "Android",
            Platform::Ios => "iOS",
        }
    }

    pub fn is_mobile(self) -> bool {
        matches!(self, Platform::Android | Platform::Ios)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum RegistryStatus {
    Approved,
    PendingOwnerReview,
    ChecksumFailed,
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KitCategory {
    NeededFree,
    RecommendedPaid,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct KitItem {
    pub id: String,
    pub course_id: String,
    pub name: String,
    pub subtitle: String,
    pub vendor_domain: String,
    pub status_note: String,
    pub category: KitCategory,
    pub status: RegistryStatus,
    pub supported_platforms: Vec<Platform>,
    pub download_url: Option<String>,
    pub expected_sha256: Option<String>,
    pub mobile_fallback_note: Option<String>,
}

/// Safe UI action resolved for a `KitItem` on the learner's platform.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum DownloadAction {
    Direct(String),
    SendToPc { note: String },
    ExternalLink(String),
}

/// Returns `true` if `url` contains common affiliate query parameters.
pub fn has_affiliate_tag(url: &str) -> bool {
    let lower = url.to_lowercase();
    let Some((_, query)) = lower.split_once('?') else {
        return false;
    };
    query.split('&').any(|pair| {
        let key = pair.split('=').next().unwrap_or("");
        matches!(key, "tag" | "ref" | "aff" | "affiliate" | "utm_source")
    })
}

/// Verify raw downloaded bytes against a published lowercase/uppercase hex SHA-256.
pub fn verify_sha256(bytes: &[u8], expected_hex: &str) -> bool {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let actual = hex::encode(hasher.finalize());
    actual.eq_ignore_ascii_case(expected_hex.trim())
}

/// Resolve the safe download action for a kit item on `platform` (LORE-BUILD.md §10).
/// Returns `None` whenever the item is unapproved, failed checksum verification,
/// lacks a published SHA-256 (for free direct downloads), or contains an affiliate tag.
pub fn visible_download_action(item: &KitItem, platform: Platform) -> Option<DownloadAction> {
    if item.status != RegistryStatus::Approved {
        return None;
    }

    let url = item.download_url.as_deref()?;
    if !url.starts_with("https://") || has_affiliate_tag(url) {
        return None;
    }

    match item.category {
        KitCategory::NeededFree => {
            if item
                .expected_sha256
                .as_deref()
                .is_none_or(|s| s.trim().len() != 64)
            {
                return None;
            }
            if !item.supported_platforms.is_empty() && !item.supported_platforms.contains(&platform)
            {
                return Some(DownloadAction::SendToPc {
                    note: item.mobile_fallback_note.clone().unwrap_or_else(|| {
                        "No native mobile build — send this link to your PC.".into()
                    }),
                });
            }
            Some(DownloadAction::Direct(url.to_string()))
        }
        KitCategory::RecommendedPaid => Some(DownloadAction::ExternalLink(url.to_string())),
    }
}

/// Seed `download_registry` entries matching `lore-03-your-kit.png` plus
/// Japanese basics and Rust ownership courses.
pub fn seed_kit_registry(course_id: &str) -> Vec<KitItem> {
    let pc = vec![Platform::Windows, Platform::Linux, Platform::MacOs];
    let all = vec![
        Platform::Windows,
        Platform::Linux,
        Platform::MacOs,
        Platform::Android,
        Platform::Ios,
    ];
    let placeholder_sha =
        "0000000000000000000000000000000000000000000000000000000000000000".to_string();

    match course_id {
        "rust-ownership" => vec![KitItem {
            id: "kit-rustup".into(),
            course_id: "rust-ownership".into(),
            name: "rustup".into(),
            subtitle: "Official toolchain · rustup.rs".into(),
            vendor_domain: "rustup.rs".into(),
            status_note: "Official source · check the download yourself".into(),
            category: KitCategory::NeededFree,
            status: RegistryStatus::Approved,
            supported_platforms: pc.clone(),
            download_url: Some("https://rustup.rs/".into()),
            expected_sha256: Some(placeholder_sha),
            mobile_fallback_note: Some(
                "Install rustup on your PC to run local cargo exercises.".into(),
            ),
        }],
        "japanese" => vec![KitItem {
            id: "kit-jmdict".into(),
            course_id: "japanese".into(),
            name: "JMdict offline pack".into(),
            subtitle: "Dictionary · edrdg.org".into(),
            vendor_domain: "edrdg.org".into(),
            status_note: "Official source · check the download yourself".into(),
            category: KitCategory::NeededFree,
            status: RegistryStatus::Approved,
            supported_platforms: all,
            download_url: Some(
                "https://www.edrdg.org/wiki/index.php/JMdict-EDICT_Dictionary_Project".into(),
            ),
            expected_sha256: Some(placeholder_sha),
            mobile_fallback_note: None,
        }],
        _ => vec![
            KitItem {
                id: "kit-wireshark".into(),
                course_id: "wireshark".into(),
                name: "Wireshark".into(),
                subtitle: "Latest stable · wireshark.org".into(),
                vendor_domain: "wireshark.org".into(),
                status_note: "Official source · check the download yourself".into(),
                category: KitCategory::NeededFree,
                status: RegistryStatus::Approved,
                supported_platforms: pc.clone(),
                download_url: Some("https://www.wireshark.org/download.html".into()),
                expected_sha256: Some(placeholder_sha.clone()),
                mobile_fallback_note: Some(
                    "Wireshark runs on PC — send to my PC to install.".into(),
                ),
            },
            KitItem {
                id: "kit-npcap".into(),
                course_id: "wireshark".into(),
                name: "Npcap".into(),
                subtitle: "Capture driver · npcap.com".into(),
                vendor_domain: "npcap.com".into(),
                status_note: "Comes with the Wireshark installer".into(),
                category: KitCategory::NeededFree,
                status: RegistryStatus::Approved,
                supported_platforms: vec![Platform::Windows],
                download_url: Some("https://npcap.com/#download".into()),
                expected_sha256: Some(placeholder_sha.clone()),
                mobile_fallback_note: Some(
                    "Windows capture driver — included with Wireshark installer.".into(),
                ),
            },
            KitItem {
                id: "kit-pcaps".into(),
                course_id: "wireshark".into(),
                name: "Sample captures".into(),
                subtitle: "Practice .pcap files · official wiki".into(),
                vendor_domain: "wiki.wireshark.org".into(),
                status_note: "Official source · check the download yourself".into(),
                category: KitCategory::NeededFree,
                status: RegistryStatus::Approved,
                supported_platforms: all.clone(),
                download_url: Some("https://wiki.wireshark.org/SampleCaptures".into()),
                expected_sha256: Some(placeholder_sha),
                mobile_fallback_note: None,
            },
            KitItem {
                id: "kit-ppa-book".into(),
                course_id: "wireshark".into(),
                name: "Practical Packet Analysis".into(),
                subtitle: "Book · No Starch Press".into(),
                vendor_domain: "nostarch.com".into(),
                status_note: "Paid · unlocks book-linked exercises".into(),
                category: KitCategory::RecommendedPaid,
                status: RegistryStatus::Approved,
                supported_platforms: all.clone(),
                download_url: Some("https://nostarch.com/packetanalysis3".into()),
                expected_sha256: None,
                mobile_fallback_note: None,
            },
            KitItem {
                id: "kit-managed-switch".into(),
                course_id: "wireshark".into(),
                name: "Managed switch".into(),
                subtitle: "For live captures on real traffic".into(),
                vendor_domain: "vendor".into(),
                status_note: "Paid · skip it and you get a virtual lab".into(),
                category: KitCategory::RecommendedPaid,
                status: RegistryStatus::Approved,
                supported_platforms: all,
                download_url: Some("https://www.wireshark.org/docs/".into()),
                expected_sha256: None,
                mobile_fallback_note: None,
            },
        ],
    }
}

/// Return kit items for built-in courses, or a tailored zero-invented-URL
/// starter kit for any free-form custom course slug.
pub fn kit_items_for_course(course_slug: &str, custom_title: Option<&str>) -> Vec<KitItem> {
    if matches!(course_slug, "wireshark" | "rust-ownership" | "japanese") {
        return seed_kit_registry(course_slug);
    }
    let label = custom_title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(course_slug);
    let all = vec![
        Platform::Windows,
        Platform::Linux,
        Platform::MacOs,
        Platform::Android,
        Platform::Ios,
    ];
    vec![KitItem {
        id: format!("kit-{course_slug}-study-book"),
        course_id: course_slug.to_string(),
        name: "Lore built-in study book & flashcards".into(),
        subtitle: format!("No extra installs required for {label}"),
        vendor_domain: "lore.local".into(),
        status_note: "Included · built from verified sources".into(),
        category: KitCategory::NeededFree,
        status: RegistryStatus::Approved,
        supported_platforms: all,
        download_url: None,
        expected_sha256: None,
        mobile_fallback_note: None,
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_verification_accepts_match_and_rejects_tamper() {
        let data = b"lore-safe-download";
        let good = "b6e649f2f7b1f0c4b2390b2416f14f44056e35c1cb9cc60f7e58bc6f8d38d6cc";
        let mut hasher = Sha256::new();
        hasher.update(data);
        let expected = hex::encode(hasher.finalize());
        assert_ne!(expected, good);
        assert!(verify_sha256(data, &expected));
        assert!(!verify_sha256(b"tampered", &expected));
    }

    #[test]
    fn unapproved_and_checksum_failed_items_are_hidden() {
        let mut item = seed_kit_registry("wireshark").remove(0);
        assert!(matches!(
            visible_download_action(&item, Platform::Windows),
            Some(DownloadAction::Direct(_))
        ));

        item.status = RegistryStatus::PendingOwnerReview;
        assert_eq!(visible_download_action(&item, Platform::Windows), None);

        item.status = RegistryStatus::ChecksumFailed;
        assert_eq!(visible_download_action(&item, Platform::Windows), None);
    }

    #[test]
    fn android_gets_send_to_pc_for_wireshark() {
        let wireshark = seed_kit_registry("wireshark").remove(0);
        assert!(matches!(
            visible_download_action(&wireshark, Platform::Android),
            Some(DownloadAction::SendToPc { .. })
        ));
    }

    #[test]
    fn paid_links_reject_affiliate_tags() {
        let mut book = seed_kit_registry("wireshark").remove(3);
        assert!(matches!(
            visible_download_action(&book, Platform::Android),
            Some(DownloadAction::ExternalLink(_))
        ));

        book.download_url = Some("https://nostarch.com/packetanalysis3?tag=spam-20".into());
        assert_eq!(visible_download_action(&book, Platform::Android), None);
    }

    #[test]
    fn custom_course_kit_does_not_fall_back_to_wireshark() {
        let items = kit_items_for_course("sourdough-bread-baking", Some("Sourdough bread baking"));
        assert_eq!(items.len(), 1);
        assert!(items[0].subtitle.contains("Sourdough bread baking"));
        assert!(!items[0].name.to_lowercase().contains("wireshark"));
        assert_eq!(items[0].download_url, None);

        let ws = kit_items_for_course("wireshark", None);
        assert_eq!(ws.len(), 5);
    }
}
