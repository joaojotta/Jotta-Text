use eframe::egui;
use std::sync::mpsc::Sender;

#[cfg(any(not(target_arch = "wasm32"), test))]
pub const MAX_FILE_BYTES: usize = 2 * 1024 * 1024;

#[derive(serde::Deserialize)]
pub struct LoadedFile {
    pub name: String,
    pub key: String,
    pub text: String,
}
#[derive(Clone, Debug, serde::Deserialize)]
pub struct ProjectEntry {
    pub name: String,
    pub key: String,
    pub depth: usize,
    pub directory: bool,
}
#[derive(Clone, Debug, serde::Deserialize)]
pub struct Project {
    pub name: String,
    pub key: String,
    pub entries: Vec<ProjectEntry>,
}
pub struct SaveRequest {
    pub id: u64,
    pub revision: u64,
    pub name: String,
    pub key: Option<String>,
    pub text: String,
    pub other_keys: Vec<String>,
}
pub enum Event {
    Opened(Result<Vec<LoadedFile>, String>),
    ProjectOpened(Result<Option<Project>, String>),
    Saved {
        id: u64,
        revision: u64,
        result: Result<Option<(String, String)>, String>,
    },
}

pub fn open_path(sender: Sender<Event>, ctx: egui::Context, key: String) {
    spawn(async move {
        #[cfg(not(target_arch = "wasm32"))]
        let result = read_path(std::path::Path::new(&key)).map(|file| vec![file]);
        #[cfg(target_arch = "wasm32")]
        let result = async { read_browser_path(&key).await.map(|file| vec![file]) }.await;
        let _ = sender.send(Event::Opened(result));
        ctx.request_repaint();
    });
}

#[cfg(target_arch = "wasm32")]
pub async fn read_browser_path(key: &str) -> Result<LoadedFile, String> {
    let json = browser::read_file(key)
        .await
        .map_err(|error| format!("{error:?}"))?
        .as_string()
        .ok_or("Invalid file response")?;
    serde_json::from_str(&json).map_err(|error| error.to_string())
}
#[cfg(target_arch = "wasm32")]
pub async fn yield_browser() {
    browser::yield_task().await;
}

pub fn open_folder(sender: Sender<Event>, ctx: egui::Context) {
    spawn(async move {
        #[cfg(not(target_arch = "wasm32"))]
        let result = if let Some(folder) = rfd::AsyncFileDialog::new().pick_folder().await {
            scan_folder(folder.path()).map(Some)
        } else {
            Ok(None)
        };
        #[cfg(target_arch = "wasm32")]
        let result = async {
            let json = browser::pick_folder()
                .await
                .map_err(|error| format!("{error:?}"))?
                .as_string()
                .ok_or("Invalid folder response")?;
            serde_json::from_str::<Option<Project>>(&json).map_err(|error| error.to_string())
        }
        .await;
        let _ = sender.send(Event::ProjectOpened(result));
        ctx.request_repaint();
    });
}

#[cfg(target_arch = "wasm32")]
pub fn restore_folder(sender: Sender<Event>, ctx: egui::Context, expected: String) {
    spawn(async move {
        let result = async {
            let json = browser::restore_folder()
                .await
                .map_err(|error| format!("{error:?}"))?
                .as_string()
                .ok_or("Invalid folder response")?;
            serde_json::from_str::<Option<Project>>(&json)
                .map(|project| project.filter(|project| project.key == expected))
                .map_err(|error| error.to_string())
        }
        .await;
        let _ = sender.send(Event::ProjectOpened(result));
        ctx.request_repaint();
    });
}
#[cfg(target_arch = "wasm32")]
pub fn project_event() -> Option<Project> {
    let json = browser::take_project();
    if json.is_empty() {
        None
    } else {
        serde_json::from_str(&json).ok()
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub fn scan_folder(path: &std::path::Path) -> Result<Project, String> {
    fn scan(
        path: &std::path::Path,
        depth: usize,
        out: &mut Vec<ProjectEntry>,
    ) -> std::io::Result<()> {
        if out.len() >= 10000 || depth > 32 {
            return Ok(());
        }
        let mut entries = std::fs::read_dir(path)?
            .filter_map(Result::ok)
            .collect::<Vec<_>>();
        entries.sort_by_key(|entry| {
            (
                !entry.file_type().is_ok_and(|kind| kind.is_dir()),
                entry.file_name().to_string_lossy().to_lowercase(),
            )
        });
        for entry in entries {
            if out.len() >= 10000 {
                break;
            }
            let kind = entry.file_type()?;
            if !kind.is_dir() && !kind.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if kind.is_dir()
                && [
                    ".git",
                    "node_modules",
                    "target",
                    "vendor",
                    "dist",
                    ".flatpak-builder",
                ]
                .contains(&name.as_str())
            {
                continue;
            }
            let path = entry.path();
            let Some(key) = path.to_str() else {
                continue;
            };
            out.push(ProjectEntry {
                name,
                key: key.into(),
                depth,
                directory: kind.is_dir(),
            });
            if kind.is_dir() {
                let _ = scan(&path, depth + 1, out);
            }
        }
        Ok(())
    }
    let path = path.canonicalize().map_err(|error| error.to_string())?;
    let key = path
        .to_str()
        .ok_or("Folder path is not valid Unicode")?
        .to_owned();
    let mut entries = Vec::new();
    scan(&path, 1, &mut entries).map_err(|error| error.to_string())?;
    Ok(Project {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        key,
        entries,
    })
}

#[cfg(any(not(target_arch = "wasm32"), test))]
pub fn decode(bytes: Vec<u8>) -> Result<String, String> {
    if bytes.len() > MAX_FILE_BYTES {
        return Err("Jotta Text currently supports files up to 2 MiB.".into());
    }
    if bytes.contains(&0) {
        return Err("Binary files are not supported in Jotta Text.".into());
    }
    String::from_utf8(bytes)
        .map_err(|_| "This file is not valid UTF-8. Open it in the current editor instead.".into())
}

#[cfg(not(target_arch = "wasm32"))]
fn spawn(task: impl Future<Output = ()> + Send + 'static) {
    std::thread::spawn(|| pollster::block_on(task));
}

#[cfg(target_arch = "wasm32")]
fn spawn(task: impl Future<Output = ()> + 'static) {
    wasm_bindgen_futures::spawn_local(task);
}

pub fn open(sender: Sender<Event>, ctx: egui::Context) {
    spawn(async move {
        #[cfg(not(target_arch = "wasm32"))]
        let result = async {
            let Some(files) = rfd::AsyncFileDialog::new().pick_files().await else {
                return Ok(Vec::new());
            };
            let mut loaded = Vec::new();
            for file in files {
                let item = read_path(file.path())?;
                loaded.push(item);
            }
            Ok(loaded)
        }
        .await;
        #[cfg(target_arch = "wasm32")]
        let result = async {
            let json = browser::pick_files()
                .await
                .map_err(|error| format!("{error:?}"))?
                .as_string()
                .ok_or("Invalid file response from browser")?;
            serde_json::from_str(&json).map_err(|error| error.to_string())
        }
        .await;
        let _ = sender.send(Event::Opened(result));
        ctx.request_repaint();
    });
}

pub fn save(sender: Sender<Event>, ctx: egui::Context, request: SaveRequest) {
    spawn(async move {
        let result = save_file(request.name, request.key, request.text, request.other_keys).await;
        let _ = sender.send(Event::Saved {
            id: request.id,
            revision: request.revision,
            result,
        });
        ctx.request_repaint();
    });
}

#[cfg(not(target_arch = "wasm32"))]
pub fn read_path(path: &std::path::Path) -> Result<LoadedFile, String> {
    use std::io::Read;
    let path = path.canonicalize().map_err(|error| error.to_string())?;
    let file = std::fs::File::open(&path).map_err(|error| error.to_string())?;
    if !file
        .metadata()
        .map_err(|error| error.to_string())?
        .is_file()
    {
        return Err("Choose a regular file.".into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(LoadedFile {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        key: path
            .to_str()
            .ok_or("Jotta Text cannot open paths containing invalid Unicode.")?
            .into(),
        text: decode(bytes)?,
    })
}

#[cfg(not(target_arch = "wasm32"))]
async fn save_file(
    name: String,
    key: Option<String>,
    text: String,
    other_keys: Vec<String>,
) -> Result<Option<(String, String)>, String> {
    let path = if let Some(key) = key {
        std::path::PathBuf::from(key)
    } else {
        let Some(file) = rfd::AsyncFileDialog::new()
            .set_file_name(&name)
            .save_file()
            .await
        else {
            return Ok(None);
        };
        file.path().to_owned()
    };
    let path = if path.exists() {
        path.canonicalize()
    } else {
        path.parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .canonicalize()
            .map(|parent| parent.join(path.file_name().unwrap_or_default()))
    }
    .map_err(|error| error.to_string())?;
    let key = path
        .to_str()
        .ok_or("Jotta Text cannot save paths containing invalid Unicode.")?
        .to_owned();
    if other_keys.contains(&key) {
        return Err("This file is already open in another tab.".into());
    }
    atomic_write(&path, text.as_bytes()).map_err(|error| error.to_string())?;
    Ok(Some((
        path.file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into(),
        key,
    )))
}

#[cfg(not(target_arch = "wasm32"))]
fn atomic_write(path: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut temporary = tempfile::NamedTempFile::new_in(
        path.parent().unwrap_or_else(|| std::path::Path::new(".")),
    )?;
    if let Ok(metadata) = std::fs::metadata(path) {
        temporary
            .as_file()
            .set_permissions(metadata.permissions())?;
    }
    temporary.write_all(bytes)?;
    temporary.as_file().sync_all()?;
    temporary.persist(path).map_err(|error| error.error)?;
    Ok(())
}

#[cfg(target_arch = "wasm32")]
async fn save_file(
    name: String,
    key: Option<String>,
    text: String,
    other_keys: Vec<String>,
) -> Result<Option<(String, String)>, String> {
    let result = browser::download_file(
        &name,
        key.is_none(),
        &text,
        &serde_json::to_string(&other_keys).map_err(|error| error.to_string())?,
        key.as_deref().unwrap_or(""),
    )
    .await
    .map_err(|error| format!("{error:?}"))?;
    Ok(result
        .as_string()
        .map(|key| (key.rsplit('/').next().unwrap_or(&key).to_owned(), key)))
}

#[cfg(target_arch = "wasm32")]
mod browser {
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(module = "/src/browser.js")]
    extern "C" {
        #[wasm_bindgen(catch)]
        pub async fn pick_files() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn pick_folder() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn restore_folder() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        pub async fn read_file(key: &str) -> Result<JsValue, JsValue>;
        pub async fn yield_task();
        pub fn take_project() -> String;
        #[wasm_bindgen(catch)]
        pub async fn download_file(
            name: &str,
            ask_name: bool,
            text: &str,
            other_keys: &str,
            original_key: &str,
        ) -> Result<JsValue, JsValue>;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_preserves_utf8_bom_and_line_endings_and_rejects_binary() {
        let text = "\u{feff}Olá 🦀\r\n日本語\n";
        assert_eq!(decode(text.as_bytes().to_vec()).unwrap(), text);
        assert!(decode(vec![0xff]).is_err());
        assert!(decode(b"a\0b".to_vec()).is_err());
        assert!(decode(vec![b'a'; MAX_FILE_BYTES + 1]).is_err());
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn native_io_is_lossless_and_failed_save_keeps_existing_content() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("é.txt");
        let original = "\u{feff}Olá\r\n";
        atomic_write(&path, original.as_bytes()).unwrap();
        assert_eq!(read_path(&path).unwrap().text, original);
        let canonical = path.canonicalize().unwrap().to_string_lossy().into_owned();
        let result = pollster::block_on(save_file(
            "é.txt".into(),
            Some(canonical.clone()),
            "new".into(),
            vec![canonical],
        ));
        assert!(result.is_err());
        assert_eq!(std::fs::read_to_string(path).unwrap(), original);
    }
}
