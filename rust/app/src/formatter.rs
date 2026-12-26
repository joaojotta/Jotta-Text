//! Formatting never writes files; results are applied only to the requested revision.
use crate::theme::Preferences;
use eframe::egui;
use jotta_text_core::{Document, Workspace};
use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

const OUTPUT_LIMIT: usize = 8 * 1024 * 1024;
struct Job {
    token: u64,
    revision: u64,
    cancelled: Arc<AtomicBool>,
}
struct Completed {
    id: u64,
    token: u64,
    result: Result<String, String>,
}
pub struct Formatter {
    jobs: BTreeMap<u64, Job>,
    next: u64,
    sender: mpsc::Sender<Completed>,
    receiver: mpsc::Receiver<Completed>,
    #[cfg(not(target_arch = "wasm32"))]
    workers: Vec<std::thread::JoinHandle<()>>,
}
impl Default for Formatter {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            jobs: BTreeMap::new(),
            next: 0,
            sender,
            receiver,
            #[cfg(not(target_arch = "wasm32"))]
            workers: Vec::new(),
        }
    }
}
pub fn parser(language: &str, filename: &str) -> Option<&'static str> {
    Some(match language {
        "JavaScript" | "JSX" => "babel",
        "TypeScript" | "TSX" => "typescript",
        "JSON" => "json",
        "HTML" => "html",
        "Vue" => "vue",
        "CSS" => match filename.rsplit('.').next().unwrap_or("") {
            "scss" => "scss",
            "less" => "less",
            _ => "css",
        },
        "SCSS" => "scss",
        "Less" => "less",
        "Markdown" => "markdown",
        "YAML" => "yaml",
        "PHP" => "php",
        _ => return None,
    })
}
impl Formatter {
    pub fn running(&self, id: u64) -> bool {
        self.jobs.contains_key(&id)
    }
    pub fn start(
        &mut self,
        doc: &Document,
        language: &str,
        prefs: &Preferences,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        if self.running(doc.id) {
            return Err("This document is already being formatted.".into());
        }
        let parser = parser(language, &doc.name)
            .or_else(|| {
                if language != "Plain Text" {
                    return None;
                }
                let source = doc.text().trim_start_matches('\u{feff}').trim_start();
                if source.starts_with("<?php") {
                    Some("php")
                } else if source.starts_with('<') {
                    Some("html")
                } else if serde_json::from_str::<serde_json::Value>(source).is_ok() {
                    Some("json")
                } else if [
                    "const ",
                    "let ",
                    "var ",
                    "function ",
                    "export ",
                    "import ",
                    "async ",
                ]
                .iter()
                .any(|prefix| source.starts_with(prefix))
                {
                    Some("babel")
                } else {
                    None
                }
            })
            .ok_or_else(|| {
                format!(
                    "No formatter for {language}. Choose a supported language in the status bar."
                )
            })?;
        if doc.len_bytes() > 2 * 1024 * 1024 {
            return Err("The formatter supports documents up to 2 MiB.".into());
        }
        self.next += 1;
        let token = self.next;
        let cancelled = Arc::new(AtomicBool::new(false));
        let payload = serde_json::json!({"source":doc.text(),"parser":parser,"tabWidth":prefs.indent_size,"useTabs":prefs.hard_tabs}).to_string();
        self.jobs.insert(
            doc.id,
            Job {
                token,
                revision: doc.revision(),
                cancelled: cancelled.clone(),
            },
        );
        let id = doc.id;
        let sender = self.sender.clone();
        let ctx = ctx.clone();
        #[cfg(not(target_arch = "wasm32"))]
        self.workers.push(std::thread::spawn(move || {
            let result = run_native(&payload, &cancelled);
            let _ = sender.send(Completed { id, token, result });
            ctx.request_repaint();
        }));
        #[cfg(target_arch = "wasm32")]
        wasm_bindgen_futures::spawn_local(async move {
            if cancelled.load(Ordering::Relaxed) {
                return;
            }
            let result = browser::format_buffer(&payload, token)
                .await
                .map_err(|error| error.as_string().unwrap_or_else(|| format!("{error:?}")))
                .and_then(|value| {
                    value
                        .as_string()
                        .ok_or_else(|| "Invalid formatter response".into())
                });
            let _ = sender.send(Completed { id, token, result });
            ctx.request_repaint();
        });
        Ok(())
    }
    pub fn cancel(&mut self, id: u64) -> bool {
        if let Some(job) = self.jobs.remove(&id) {
            job.cancelled.store(true, Ordering::Relaxed);
            #[cfg(target_arch = "wasm32")]
            browser::cancel_format(job.token);
            true
        } else {
            false
        }
    }
    pub fn poll(&mut self, workspace: &mut Workspace) -> Vec<String> {
        #[cfg(not(target_arch = "wasm32"))]
        self.workers.retain(|worker| !worker.is_finished());
        let closed: Vec<_> = self
            .jobs
            .keys()
            .copied()
            .filter(|id| !workspace.documents.iter().any(|doc| doc.id == *id))
            .collect();
        for id in closed {
            self.cancel(id);
        }
        let mut messages = Vec::new();
        while let Ok(done) = self.receiver.try_recv() {
            let Some(job) = self
                .jobs
                .get(&done.id)
                .filter(|job| job.token == done.token)
            else {
                continue;
            };
            let revision = job.revision;
            self.jobs.remove(&done.id);
            let Some(doc) = workspace.documents.iter_mut().find(|doc| doc.id == done.id) else {
                continue;
            };
            messages.push(match done.result {
                Err(error) => format!("Formatting failed: {error}"),
                Ok(_) if doc.revision() != revision => "Formatting skipped because the document changed. Format again to use your latest edits.".into(),
                Ok(text) if text.len() > OUTPUT_LIMIT => "Formatting failed: output exceeds the formatter limit.".into(),
                Ok(text) => {
                    let selection = doc.selection();
                    doc.begin_edit();
                    doc.replace(0..doc.len_chars(), &text);
                    doc.select(selection.anchor, selection.caret);
                    doc.end_edit();
                    format!("Formatted {}", doc.name)
                }
            });
        }
        messages
    }
}
impl Drop for Formatter {
    fn drop(&mut self) {
        let ids: Vec<_> = self.jobs.keys().copied().collect();
        for id in ids {
            self.cancel(id);
        }
        #[cfg(not(target_arch = "wasm32"))]
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn directory() -> Result<std::path::PathBuf, String> {
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let base = exe.parent().ok_or("Missing executable directory")?;
    [
        base.join("../share/jotta-text/formatter"),
        base.join("share/jotta-text/formatter"),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist/formatter"),
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../formatter"),
    ]
    .into_iter()
    .find(|path| path.join("run.mjs").is_file())
    .ok_or_else(|| {
        "Bundled formatter is missing. Rebuild Jotta Text with scripts/build-native.sh.".into()
    })
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn run_native(payload: &str, cancelled: &AtomicBool) -> Result<String, String> {
    use std::{
        io::{Read, Write},
        process::{Command, Stdio},
        time::{Duration, Instant},
    };
    let directory = directory()?;
    let mut command = Command::new(directory.join(if cfg!(windows) { "node.exe" } else { "node" }));
    command
        .arg(directory.join("run.mjs"))
        .env_remove("NODE_OPTIONS")
        .env_remove("NODE_PATH")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn().map_err(|error| error.to_string())?;
    let mut input = child.stdin.take().unwrap();
    let payload = payload.to_owned();
    let writer = std::thread::spawn(move || {
        input.write_all(payload.as_bytes())?;
        input.write_all(b"\n")
    });
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    let output = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stdout
            .take((OUTPUT_LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .map(|_| bytes)
    });
    let errors = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        stderr.take(65537).read_to_end(&mut bytes).map(|_| bytes)
    });
    let started = Instant::now();
    let status = loop {
        if cancelled.load(Ordering::Relaxed) || started.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            let _ = child.wait();
            break Err(if cancelled.load(Ordering::Relaxed) {
                "Formatting cancelled."
            } else {
                "Formatting timed out. Your document was left unchanged."
            }
            .to_owned());
        }
        match child.try_wait() {
            Ok(Some(status)) => break Ok(status),
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                break Err(error.to_string());
            }
        }
    };
    let written = writer
        .join()
        .map_err(|_| "Formatter input failed")?
        .map_err(|error| error.to_string());
    let bytes = output
        .join()
        .map_err(|_| "Formatter output failed")?
        .map_err(|error| error.to_string())?;
    let errors = errors
        .join()
        .map_err(|_| "Formatter diagnostics failed")?
        .map_err(|error| error.to_string())?;
    let status = status?;
    if !status.success() {
        return Err(String::from_utf8_lossy(&errors)
            .chars()
            .take(2000)
            .collect());
    }
    written?;
    if bytes.len() > OUTPUT_LIMIT {
        return Err("Formatter output is too large.".into());
    }
    String::from_utf8(bytes).map_err(|error| error.to_string())
}

#[cfg(target_arch = "wasm32")]
mod browser {
    #[wasm_bindgen::prelude::wasm_bindgen(module = "/src/browser.js")]
    extern "C" {
        #[wasm_bindgen(catch)]
        pub async fn format_buffer(
            payload: &str,
            token: u64,
        ) -> Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>;
        pub fn cancel_format(token: u64);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn bundled_prettier_formats_supported_languages_and_reports_invalid_code() {
        for (parser, source, expected) in [
            ("babel", "const answer=42", "const answer = 42;\n"),
            (
                "typescript",
                "const answer:number=42",
                "const answer: number = 42;\n",
            ),
            ("html", "<div><p>Hi</p></div>", "<div><p>Hi</p></div>\n"),
            ("css", "a{color:red}", "a {\n  color: red;\n}\n"),
            ("json", "{\"x\":1}", "{ \"x\": 1 }\n"),
            ("markdown", "# Hello", "# Hello\n"),
            ("yaml", "name:  test", "name: test\n"),
            ("php", "<?php $x=1;", "<?php $x = 1;\n"),
            (
                "babel",
                "\u{feff}const x=1;\r\n",
                "\u{feff}const x = 1;\r\n",
            ),
        ] {
            let payload =
                serde_json::json!({"source":source,"parser":parser,"tabWidth":2,"useTabs":false})
                    .to_string();
            assert_eq!(
                run_native(&payload, &AtomicBool::new(false)).unwrap(),
                expected,
                "{parser}"
            );
        }
        let payload =
            serde_json::json!({"source":"const =","parser":"babel","tabWidth":2,"useTabs":false})
                .to_string();
        assert!(run_native(&payload, &AtomicBool::new(false)).is_err());
        assert!(run_native(&payload, &AtomicBool::new(true)).is_err());
    }

    #[test]
    fn completion_is_undoable_and_never_overwrites_newer_or_cancelled_edits() {
        let mut workspace = Workspace::default();
        let id = workspace.open("sample.js".into(), Some("sample.js".into()), "const x=1");
        let mut formatter = Formatter::default();
        let queued = |formatter: &mut Formatter, doc: &Document, token| {
            formatter.jobs.insert(
                doc.id,
                Job {
                    token,
                    revision: doc.revision(),
                    cancelled: Arc::new(AtomicBool::new(false)),
                },
            );
            formatter
                .sender
                .send(Completed {
                    id: doc.id,
                    token,
                    result: Ok("const x = 1;\n".into()),
                })
                .unwrap();
        };
        queued(&mut formatter, workspace.active().unwrap(), 1);
        workspace.new_document();
        formatter.poll(&mut workspace);
        assert_ne!(
            workspace.active().unwrap().id,
            id,
            "formatting stole another tab's focus"
        );
        let doc = &mut workspace.documents[0];
        assert_eq!(doc.text(), "const x = 1;\n");
        assert!(doc.is_dirty());
        doc.undo();
        assert_eq!(doc.text(), "const x=1");
        queued(&mut formatter, doc, 2);
        doc.replace(9..9, " // newer");
        formatter.poll(&mut workspace);
        assert!(workspace.documents[0].text().contains("newer"));
        queued(&mut formatter, &workspace.documents[0], 3);
        formatter.cancel(id);
        assert!(formatter.poll(&mut workspace).is_empty());
        assert!(workspace.documents[0].text().contains("newer"));
    }
}
