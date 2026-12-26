//! Owner-only JSON maps for provider keys and storage passwords.
use std::collections::HashMap;
use std::io::Write;
use std::path::Path;

pub type Secrets = HashMap<String, String>;

/// A missing file is an empty map. An unreadable or damaged one is an error, so
/// a caller that saves afterwards cannot wipe every other stored key.
pub fn load(path: &Path) -> Result<Secrets, String> {
    match std::fs::read_to_string(path) {
        Ok(raw) => serde_json::from_str(&raw)
            .map_err(|_| format!("{} is damaged. Repair or move it.", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Secrets::new()),
        Err(e) => Err(format!("read {}: {e}", path.display())),
    }
}

/// Write beside the target with owner-only access, then rename. The keys are
/// never readable by others and a crash leaves the previous file whole.
pub fn save(path: &Path, map: &Secrets) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create config dir: {e}"))?;
    }
    let data = serde_json::to_vec_pretty(map).map_err(|e| format!("serialize secrets: {e}"))?;
    // Keep staging files distinct even when two updates overlap, or when
    // separate configuration files share the same stem.
    let mut nonce = [0; 16];
    getrandom::fill(&mut nonce).map_err(|e| format!("stage secrets: {e}"))?;
    let staged = path.with_extension(format!("{}.tmp", hex::encode(nonce)));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&staged)
        .map_err(|e| format!("stage secrets: {e}"))?;
    let written = file
        .write_all(&data)
        .and_then(|()| file.sync_all())
        .and_then(|()| {
            drop(file);
            std::fs::rename(&staged, path)
        });
    if written.is_err() {
        let _ = std::fs::remove_file(&staged);
    }
    written.map_err(|e| format!("write secrets file: {e}"))
}

#[test]
fn saving_leaves_other_staged_files_untouched() {
    let dir = std::env::temp_dir().join(format!("lore-stage-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let unrelated = dir.join("config.tmp");
    std::fs::write(&unrelated, "in progress").unwrap();
    let path = dir.join("config.json");
    save(&path, &Secrets::new()).unwrap();
    assert_eq!(std::fs::read_to_string(&unrelated).unwrap(), "in progress");
    std::fs::remove_file(unrelated).unwrap();
    std::fs::remove_file(path).unwrap();
    std::fs::remove_dir(dir).unwrap();
}

#[test]
fn damaged_file_is_reported_and_saves_replace_the_whole_map() {
    let path = std::env::temp_dir().join(format!("lore-secret-file-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&path);
    assert!(load(&path).unwrap().is_empty());
    save(&path, &Secrets::from([("claude".into(), "one".into())])).unwrap();
    save(&path, &Secrets::from([("gemini".into(), "two".into())])).unwrap();
    assert_eq!(load(&path).unwrap().len(), 1);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    std::fs::write(&path, "{\"claude\":").unwrap();
    assert!(load(&path).is_err());
    std::fs::remove_file(path).unwrap();
}
