//! Read the former preview's recovery and appearance without modifying it.
#[cfg(not(target_arch = "wasm32"))]
pub fn previous() -> std::collections::BTreeMap<String, String> {
    let mut paths = Vec::new();
    if let Some(path) = eframe::storage_dir("io.github.joaojotta.JottaText.RustPreview") {
        paths.push(path.join("app.ron"));
    }
    if let Some(home) = std::env::var_os("HOME") {
        paths.push(std::path::PathBuf::from(home).join(".var/app/io.github.joaojotta.JottaText.RustPreview/data/io.github.joaojotta.jottatext.rustpreview/app.ron"));
    }
    read(&paths)
}

#[cfg(not(target_arch = "wasm32"))]
fn read(paths: &[std::path::PathBuf]) -> std::collections::BTreeMap<String, String> {
    use std::{collections::BTreeMap, io::Read};
    for path in paths {
        let Ok(file) = std::fs::File::open(path) else {
            continue;
        };
        let mut bytes = Vec::new();
        if file
            .take(16 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() > 16 * 1024 * 1024
        {
            continue;
        }
        if let Ok(mut values) = ron::de::from_bytes::<BTreeMap<String, String>>(&bytes) {
            values.retain(|key, value| match key.as_str() {
                "jotta-rust-session-v1" => {
                    serde_json::from_str::<jotta_text_core::Session>(value).is_ok()
                }
                "jotta-rust-appearance-v1" => {
                    serde_json::from_str::<crate::theme::Preferences>(value).is_ok()
                }
                _ => false,
            });
            if !values.is_empty() {
                return values;
            }
        }
    }
    BTreeMap::new()
}

#[cfg(target_arch = "wasm32")]
pub fn previous() -> std::collections::BTreeMap<String, String> {
    Default::default()
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    #[test]
    fn migration_preserves_unsaved_buffers_and_preferences_without_touching_source() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join("app.ron");
        let values = std::collections::BTreeMap::from([
            (
                "jotta-rust-session-v1",
                r#"{"documents":[{"name":"Untitled 1","key":null,"text":"unsaved 🦀","dirty":true}],"active":0}"#,
            ),
            (
                "jotta-rust-appearance-v1",
                r#"{"line_height":1.0,"restore_folders":false}"#,
            ),
            ("other-key", "ignore this"),
        ]);
        let original = ron::to_string(&values).unwrap();
        std::fs::write(&path, &original).unwrap();
        let migrated = read(std::slice::from_ref(&path));
        assert_eq!(migrated.len(), 2);
        assert!(migrated["jotta-rust-session-v1"].contains("unsaved 🦀"));
        assert_eq!(std::fs::read_to_string(path).unwrap(), original);
    }
}
