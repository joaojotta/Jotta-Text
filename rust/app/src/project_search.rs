//! Read-only project search, with cancellable background work and bounded results.
use crate::platform;
use eframe::egui;
use jotta_text_core::Workspace;
use regex::{Regex, RegexBuilder};
use std::{
    collections::BTreeMap,
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

pub const MAX_RESULTS: usize = 2000;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Query {
    pub text: String,
    pub case_sensitive: bool,
    pub regex: bool,
}
impl Query {
    pub fn compile(&self) -> Result<Regex, String> {
        let pattern = if self.regex {
            self.text.clone()
        } else {
            regex::escape(&self.text)
        };
        RegexBuilder::new(&pattern)
            .case_insensitive(!self.case_sensitive)
            .multi_line(true)
            .size_limit(1024 * 1024)
            .build()
            .map_err(|error| error.to_string())
    }
}
#[derive(Clone, Debug)]
pub struct Hit {
    pub range: Range<usize>,
    pub line: usize,
    pub column: usize,
    pub before: String,
    pub matched: String,
    pub after: String,
}
pub struct FileHits {
    pub key: String,
    pub relative: String,
    pub hits: Vec<Hit>,
}
#[derive(Default)]
pub struct Results {
    pub files: Vec<FileHits>,
    pub count: usize,
    pub skipped: usize,
    pub limited: bool,
}
pub fn matches(source: &str, regex: &Regex, limit: usize, cancel: &AtomicBool) -> Vec<Hit> {
    let mut hits = Vec::new();
    let (mut previous, mut chars, mut line, mut line_start, mut line_chars) = (0, 0, 1, 0, 0);
    for found in regex.find_iter(source).take(limit) {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let advanced = &source[previous..found.start()];
        chars += advanced.chars().count();
        line += advanced.bytes().filter(|byte| *byte == b'\n').count();
        if let Some(newline) = advanced.rfind('\n') {
            line_start = previous + newline + 1;
            line_chars = chars - advanced[newline + 1..].chars().count();
        }
        previous = found.start();
        let prefix = &source[line_start..found.start()];
        let before: String = prefix
            .chars()
            .rev()
            .take(40)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let matched: String = found
            .as_str()
            .chars()
            .take_while(|ch| !matches!(ch, '\r' | '\n'))
            .take(120)
            .collect();
        let after = if found.as_str().contains(['\n', '\r']) || matched.len() != found.len() {
            String::new()
        } else {
            source[found.end()..]
                .chars()
                .take_while(|ch| !matches!(ch, '\r' | '\n'))
                .take(120)
                .collect()
        };
        hits.push(Hit {
            range: chars..chars + found.as_str().chars().count(),
            line,
            column: chars - line_chars + 1,
            before,
            matched,
            after,
        });
    }
    hits
}
fn relative(root: &str, key: &str) -> Option<String> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::path::Path::new(key)
            .strip_prefix(root)
            .ok()
            .and_then(|path| path.to_str())
            .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
    }
    #[cfg(target_arch = "wasm32")]
    {
        key.strip_prefix(root.strip_prefix("browser:").unwrap_or(root))
            .and_then(|path| path.strip_prefix('/'))
            .map(str::to_owned)
    }
}
pub fn buffers(root: &str, workspace: &Workspace) -> BTreeMap<String, String> {
    workspace
        .documents
        .iter()
        .filter_map(|doc| {
            let key = doc.key.as_ref()?;
            relative(root, key)?;
            Some((key.clone(), doc.text().to_owned()))
        })
        .collect()
}
pub struct Engine {
    sender: mpsc::Sender<(u64, Result<Results, String>)>,
    receiver: mpsc::Receiver<(u64, Result<Results, String>)>,
    generation: u64,
    cancel: Arc<AtomicBool>,
    pub running: bool,
}
impl Default for Engine {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            sender,
            receiver,
            generation: 0,
            cancel: Arc::new(AtomicBool::new(false)),
            running: false,
        }
    }
}
impl Engine {
    pub fn cancel(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        self.generation += 1;
        self.running = false;
    }
    pub fn start(
        &mut self,
        project: platform::Project,
        query: Query,
        open: BTreeMap<String, String>,
        hidden: bool,
        ctx: egui::Context,
    ) -> Result<(), String> {
        self.cancel();
        let regex = query.compile()?;
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = self.cancel.clone();
        let generation = self.generation;
        let sender = self.sender.clone();
        self.running = true;
        #[cfg(not(target_arch = "wasm32"))]
        std::thread::spawn(move || {
            let result = (|| {
                let project = platform::scan_folder(std::path::Path::new(&project.key))?;
                let mut scan = Scan::new(project, regex, open, hidden, cancel.clone());
                for key in std::mem::take(&mut scan.keys) {
                    if cancel.load(Ordering::Relaxed) || scan.results.count >= MAX_RESULTS {
                        break;
                    }
                    let source = scan.open.remove(&key).map(Ok).unwrap_or_else(|| {
                        let file = platform::read_path(std::path::Path::new(&key))?;
                        relative(&scan.root, &file.key).ok_or("Outside the project")?;
                        Ok(file.text)
                    });
                    scan.add(key, source);
                }
                Ok(scan.results)
            })();
            if !cancel.load(Ordering::Relaxed) {
                let _ = sender.send((generation, result));
                ctx.request_repaint();
            }
        });
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            let mut scan = Scan::new(project, regex, open, hidden, cancel.clone());
            for (index, key) in std::mem::take(&mut scan.keys).into_iter().enumerate() {
                if cancel.load(Ordering::Relaxed) || scan.results.count >= MAX_RESULTS {
                    break;
                }
                let source = if let Some(source) = scan.open.remove(&key) {
                    Ok(source)
                } else {
                    platform::read_browser_path(&key)
                        .await
                        .map(|file| file.text)
                };
                let large = source.as_ref().is_ok_and(|text| text.len() >= 65536);
                scan.add(key, source);
                // Batch small cached files to avoid one timer delay per file.
                if large || index % 16 == 15 {
                    platform::yield_browser().await;
                }
            }
            if !cancel.load(Ordering::Relaxed) {
                let _ = sender.send((generation, Ok(scan.results)));
                ctx.request_repaint();
            }
        });
        Ok(())
    }
    pub fn poll(&mut self) -> Option<Result<Results, String>> {
        let mut latest = None;
        while let Ok((generation, result)) = self.receiver.try_recv() {
            if generation == self.generation {
                self.running = false;
                latest = Some(result);
            }
        }
        latest
    }
}
impl Drop for Engine {
    fn drop(&mut self) {
        self.cancel();
    }
}
struct Scan {
    root: String,
    regex: Regex,
    open: BTreeMap<String, String>,
    keys: Vec<String>,
    cancel: Arc<AtomicBool>,
    results: Results,
}
impl Scan {
    fn new(
        project: platform::Project,
        regex: Regex,
        open: BTreeMap<String, String>,
        hidden: bool,
        cancel: Arc<AtomicBool>,
    ) -> Self {
        let mut keys: Vec<_> = project
            .entries
            .iter()
            .filter(|entry| !entry.directory)
            .map(|entry| entry.key.clone())
            .chain(open.keys().cloned())
            .collect();
        keys.sort();
        keys.dedup();
        keys.retain(|key| {
            relative(&project.key, key)
                .is_some_and(|path| hidden || !path.split('/').any(|part| part.starts_with('.')))
        });
        let limited = project.entries.len() >= 10000;
        Self {
            root: project.key,
            regex,
            open,
            keys,
            cancel,
            results: Results {
                limited,
                ..Default::default()
            },
        }
    }
    fn add(&mut self, key: String, source: Result<String, String>) {
        let Ok(source) = source else {
            self.results.skipped += 1;
            return;
        };
        let hits = matches(
            &source,
            &self.regex,
            MAX_RESULTS - self.results.count,
            &self.cancel,
        );
        if hits.is_empty() {
            return;
        }
        self.results.count += hits.len();
        self.results.limited |= self.results.count >= MAX_RESULTS;
        self.results.files.push(FileHits {
            relative: relative(&self.root, &key).unwrap_or_else(|| key.clone()),
            key,
            hits,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn searches_unopened_files_and_unsaved_buffers_without_writes_or_stale_results() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().canonicalize().unwrap();
        std::fs::create_dir(root.join("nested")).unwrap();
        std::fs::create_dir(root.join("node_modules")).unwrap();
        for (path, text) in [
            ("open.txt", "saved"),
            ("nested/closed.txt", "needle café"),
            (".hidden", "needle"),
            ("node_modules/skipped.txt", "needle"),
        ] {
            std::fs::write(root.join(path), text).unwrap();
        }
        std::fs::write(root.join("binary"), b"needle\0binary").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(std::env::temp_dir(), root.join("outside")).unwrap();
        let project = platform::scan_folder(&root).unwrap();
        let mut workspace = Workspace::default();
        workspace.open(
            "open.txt".into(),
            Some(root.join("open.txt").to_str().unwrap().into()),
            "saved",
        );
        workspace.active_mut().unwrap().replace(0..0, "needle ");
        let mut engine = Engine::default();
        let query = Query {
            text: "needle".into(),
            ..Default::default()
        };
        let ctx = egui::Context::default();
        engine
            .start(
                project.clone(),
                query.clone(),
                buffers(&project.key, &workspace),
                false,
                ctx.clone(),
            )
            .unwrap();
        // A superseded search must never replace the latest query's results.
        engine
            .start(
                project.clone(),
                Query {
                    text: "missing".into(),
                    ..Default::default()
                },
                buffers(&project.key, &workspace),
                false,
                ctx.clone(),
            )
            .unwrap();
        let wait = |engine: &mut Engine| {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                if let Some(result) = engine.poll() {
                    break result.unwrap();
                }
                assert!(
                    std::time::Instant::now() < deadline,
                    "Search did not finish"
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        };
        assert_eq!(wait(&mut engine).count, 0);
        engine
            .start(
                project.clone(),
                query.clone(),
                buffers(&project.key, &workspace),
                false,
                ctx.clone(),
            )
            .unwrap();
        let results = wait(&mut engine);
        assert_eq!(results.count, 2);
        assert_eq!(results.skipped, 1);
        assert_eq!(
            results
                .files
                .iter()
                .map(|file| file.relative.as_str())
                .collect::<Vec<_>>(),
            vec!["nested/closed.txt", "open.txt"]
        );
        engine
            .start(
                project.clone(),
                query,
                buffers(&project.key, &workspace),
                true,
                ctx,
            )
            .unwrap();
        assert_eq!(wait(&mut engine).count, 3);
        assert_eq!(
            std::fs::read_to_string(root.join("open.txt")).unwrap(),
            "saved"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("nested/closed.txt")).unwrap(),
            "needle café"
        );
        assert!(workspace.active().unwrap().is_dirty());
        engine.cancel();
        assert!(!engine.running);
    }
    #[test]
    fn unicode_crlf_multiline_and_long_lines_have_exact_navigation_ranges() {
        let source = "🦀 café CAFÉ\r\nnext café\n";
        let regex = Query {
            text: "café".into(),
            ..Default::default()
        }
        .compile()
        .unwrap();
        let hits = matches(source, &regex, 10, &AtomicBool::new(false));
        assert_eq!(
            hits.iter()
                .map(|hit| (hit.range.clone(), hit.line, hit.column))
                .collect::<Vec<_>>(),
            vec![(2..6, 1, 3), (7..11, 1, 8), (18..22, 2, 6)]
        );
        assert_eq!(hits[2].matched, "café");
        let regex = Query {
            text: "CAFÉ\\r\\nnext".into(),
            regex: true,
            case_sensitive: true,
        }
        .compile()
        .unwrap();
        assert_eq!(
            matches(source, &regex, 10, &AtomicBool::new(false))[0].range,
            7..17
        );
        let source = "x".repeat(10000);
        let hits = matches(
            &source,
            &Query {
                text: "x".into(),
                ..Default::default()
            }
            .compile()
            .unwrap(),
            2000,
            &AtomicBool::new(false),
        );
        assert_eq!(hits.len(), 2000);
        assert!(
            hits.iter()
                .all(|hit| hit.before.len() <= 40 && hit.after.len() <= 120)
        );
    }
    #[test]
    fn cancellation_and_invalid_patterns_do_not_produce_results() {
        let query = Query {
            text: "[".into(),
            regex: true,
            ..Default::default()
        };
        assert!(query.compile().is_err());
        let regex = Query {
            text: "café".into(),
            case_sensitive: true,
            ..Default::default()
        }
        .compile()
        .unwrap();
        assert_eq!(
            matches("CAFÉ café", &regex, 10, &AtomicBool::new(false)).len(),
            1
        );
        assert!(matches("café", &regex, 10, &AtomicBool::new(true)).is_empty());
    }
}
