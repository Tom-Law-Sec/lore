//! Cloud storage connection config types (`Nextcloud`, `Google Drive`, `OneDrive`)
//! plus optional Piped/NewPipe video instance URL (`lore-core`).
//!
//! Security invariant: raw app passwords / OAuth tokens are NEVER stored here.
//! Only `credential_configured` and masked `credential_hint` cross the API/UI.

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum CloudStorageKind {
    Nextcloud,
    GoogleDrive,
    #[serde(rename = "onedrive")]
    OneDrive,
}

impl CloudStorageKind {
    pub fn all() -> [CloudStorageKind; 3] {
        [
            CloudStorageKind::Nextcloud,
            CloudStorageKind::GoogleDrive,
            CloudStorageKind::OneDrive,
        ]
    }

    pub fn id(self) -> &'static str {
        match self {
            CloudStorageKind::Nextcloud => "nextcloud",
            CloudStorageKind::GoogleDrive => "google_drive",
            CloudStorageKind::OneDrive => "onedrive",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            CloudStorageKind::Nextcloud => "Nextcloud (WebDAV)",
            CloudStorageKind::GoogleDrive => "Google Drive",
            CloudStorageKind::OneDrive => "OneDrive",
        }
    }

    pub fn tagline(self) -> &'static str {
        match self {
            CloudStorageKind::Nextcloud => "Self-hosted WebDAV folder · syncs coursework & uploads",
            CloudStorageKind::GoogleDrive => "Google Drive folder or OAuth bridge endpoint",
            CloudStorageKind::OneDrive => "Microsoft OneDrive / Graph bridge endpoint",
        }
    }

    pub fn default_url(self) -> &'static str {
        match self {
            CloudStorageKind::Nextcloud => "https://cloud.example.com/remote.php/dav/files/user",
            CloudStorageKind::GoogleDrive => "https://www.googleapis.com/drive/v3",
            CloudStorageKind::OneDrive => "https://graph.microsoft.com/v1.0/me/drive",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CloudStoragePublicConfig {
    pub kind: CloudStorageKind,
    pub endpoint_url: String,
    pub folder_path: String,
    pub enabled: bool,
    pub credential_configured: bool,
    pub credential_hint: Option<String>,
}

impl CloudStoragePublicConfig {
    pub fn default_for(kind: CloudStorageKind) -> Self {
        Self {
            kind,
            endpoint_url: kind.default_url().to_string(),
            folder_path: "/Lore".to_string(),
            enabled: false,
            credential_configured: false,
            credential_hint: None,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct CloudStorageSettings {
    pub providers: Vec<CloudStoragePublicConfig>,
    /// Optional Piped instance URL for video clip embeds (empty = NewPipe).
    #[serde(default)]
    pub piped_instance_url: String,
}

impl Default for CloudStorageSettings {
    fn default() -> Self {
        Self {
            providers: CloudStorageKind::all()
                .into_iter()
                .map(CloudStoragePublicConfig::default_for)
                .collect(),
            piped_instance_url: String::new(),
        }
    }
}

impl CloudStorageSettings {
    pub fn normalize(&mut self) {
        for kind in CloudStorageKind::all() {
            if !self.providers.iter().any(|p| p.kind == kind) {
                self.providers
                    .push(CloudStoragePublicConfig::default_for(kind));
            }
        }
        self.providers.sort_by_key(|p| {
            CloudStorageKind::all()
                .iter()
                .position(|k| *k == p.kind)
                .unwrap_or(99)
        });
    }

    pub fn get(&self, kind: CloudStorageKind) -> Option<&CloudStoragePublicConfig> {
        self.providers.iter().find(|p| p.kind == kind)
    }

    pub fn get_mut(&mut self, kind: CloudStorageKind) -> &mut CloudStoragePublicConfig {
        self.normalize();
        self.providers
            .iter_mut()
            .find(|p| p.kind == kind)
            .expect("normalized storage settings always contain all 3 providers")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_storage_settings_contain_all_three_providers() {
        let s = CloudStorageSettings::default();
        assert_eq!(s.providers.len(), 3);
        for k in CloudStorageKind::all() {
            let entry = s.get(k).expect("present");
            assert!(!entry.endpoint_url.is_empty());
            assert!(!entry.credential_configured);
        }
    }
}
