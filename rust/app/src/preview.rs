//! Live preview transports editor snapshots without saving or executing buffers.
use eframe::egui;
use jotta_text_core::{Document, Workspace};
use std::collections::BTreeMap;

const SNAPSHOT_LIMIT: usize = 8 * 1024 * 1024;
type Stamp = Vec<(u64, u64, bool, Option<String>)>;
struct Target {
    root: String,
    entry: String,
    virtual_doc: Option<u64>,
    #[cfg(not(target_arch = "wasm32"))]
    temporary: Option<tempfile::TempDir>,
}
pub struct Preview {
    target: Option<Target>,
    stamp: Option<Stamp>,
    last_sent: f64,
    sequence: u64,
    #[cfg(not(target_arch = "wasm32"))]
    native: Option<native::Server>,
}
impl Default for Preview {
    fn default() -> Self {
        Self {
            target: None,
            stamp: None,
            last_sent: f64::NEG_INFINITY,
            sequence: 0,
            #[cfg(not(target_arch = "wasm32"))]
            native: None,
        }
    }
}
fn editable(name: &str) -> bool {
    matches!(
        name.rsplit('.')
            .next()
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str(),
        "html" | "htm" | "xhtml" | "css" | "js" | "mjs" | "cjs" | "json" | "svg" | "txt"
    )
}
fn html(doc: &Document, language: &str) -> bool {
    let source = doc.text().trim_start_matches('\u{feff}').trim_start();
    language == "HTML"
        || matches!(
            doc.name
                .rsplit('.')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "html" | "htm" | "xhtml"
        )
        || (doc.key.is_none()
            && language == "Plain Text"
            && source.starts_with('<')
            && !source.starts_with("<?php"))
}
fn stamp(workspace: &Workspace) -> Stamp {
    workspace
        .documents
        .iter()
        .map(|doc| (doc.id, doc.revision(), doc.is_dirty(), doc.key.clone()))
        .collect()
}
fn snapshot(target: &Target, workspace: &Workspace, sequence: u64) -> Result<String, String> {
    let mut files = BTreeMap::new();
    let mut bytes = 0;
    for doc in &workspace.documents {
        let relative = if target.virtual_doc == Some(doc.id) {
            Some(target.entry.clone())
        } else if let Some(key) = &doc.key {
            #[cfg(not(target_arch = "wasm32"))]
            {
                if doc.is_dirty() && editable(key) {
                    std::path::Path::new(key)
                        .strip_prefix(&target.root)
                        .ok()
                        .and_then(|path| path.to_str())
                        .map(|path| path.replace(std::path::MAIN_SEPARATOR, "/"))
                } else {
                    None
                }
            }
            #[cfg(target_arch = "wasm32")]
            {
                if editable(key) {
                    Some(key.clone())
                } else {
                    None
                }
            }
        } else {
            None
        };
        if let Some(path) = relative {
            bytes += doc.len_bytes();
            if bytes > SNAPSHOT_LIMIT {
                return Err("Live preview supports up to 8 MiB of open text buffers.".into());
            }
            files.insert(path, doc.text());
        }
    }
    Ok(serde_json::json!({"entry":target.entry,"files":files,"revision":sequence}).to_string())
}
impl Preview {
    pub fn running(&self) -> bool {
        self.target.is_some()
    }
    pub fn stop(&mut self) {
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.native = None;
        }
        #[cfg(target_arch = "wasm32")]
        browser::close_preview();
        self.target = None;
        self.stamp = None;
        self.last_sent = f64::NEG_INFINITY;
    }
    pub fn open(
        &mut self,
        workspace: &Workspace,
        language: &str,
        project: Option<&str>,
        ctx: &egui::Context,
    ) -> Result<(), String> {
        let mut target = self.resolve(workspace, language, project)?;
        self.sequence += 1;
        let payload = snapshot(&target, workspace, self.sequence)?;
        #[cfg(not(target_arch = "wasm32"))]
        {
            if self
                .target
                .as_ref()
                .is_some_and(|old| old.root == target.root)
                && self.native.is_some()
            {
                if let Some(old) = self.target.as_mut() {
                    target.temporary = old.temporary.take();
                }
                self.target = Some(target);
                self.stamp = None;
                self.last_sent = f64::NEG_INFINITY;
                if let Some(server) = self.native.as_mut() {
                    server.open_after = Some(self.sequence);
                    if server.send(payload) {
                        self.stamp = Some(stamp(workspace));
                        self.last_sent = ctx.input(|input| input.time);
                    }
                }
                return Ok(());
            }
            self.stop();
            self.native = Some(native::Server::start(
                &target.root,
                &target.entry,
                payload,
                self.sequence,
                ctx.clone(),
            ));
        }
        #[cfg(target_arch = "wasm32")]
        {
            let _ = &mut target;
            browser::open_preview(&payload);
        }
        self.target = Some(target);
        self.stamp = Some(stamp(workspace));
        self.last_sent = ctx.input(|input| input.time);
        ctx.request_repaint();
        Ok(())
    }
    #[cfg(not(target_arch = "wasm32"))]
    fn resolve(
        &self,
        workspace: &Workspace,
        language: &str,
        project: Option<&str>,
    ) -> Result<Target, String> {
        use std::path::{Path, PathBuf};
        let doc = workspace.active();
        let current = doc.and_then(|doc| doc.key.as_deref()).map(Path::new);
        let page = doc.is_some_and(|doc| {
            html(doc, language) || doc.name.to_ascii_lowercase().ends_with(".php")
        });
        let mut root = project.map(PathBuf::from);
        if page
            && let Some(path) = current
            && root.as_ref().is_none_or(|root| !path.starts_with(root))
        {
            root = path.parent().map(PathBuf::from);
        }
        let virtual_doc = doc.filter(|doc| doc.key.is_none() && html(doc, language));
        let mut temporary = None;
        if root.is_none()
            && let Some(doc) = virtual_doc
        {
            if let Some(old) = self
                .target
                .as_ref()
                .filter(|old| old.virtual_doc == Some(doc.id))
            {
                root = Some(PathBuf::from(&old.root));
            } else {
                let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
                root = Some(directory.path().to_owned());
                temporary = Some(directory);
            }
        }
        let root = root.ok_or("Open an HTML or PHP file, or a project folder, to start Web Preview. Untitled HTML can also be previewed.")?
            .canonicalize().map_err(|error| error.to_string())?;
        let entry = if let Some(doc) = virtual_doc {
            format!("__jotta_text_unsaved_{}.html", doc.id)
        } else if page {
            current
                .and_then(|path| path.strip_prefix(&root).ok())
                .and_then(|path| path.to_str())
                .unwrap_or("")
                .replace(std::path::MAIN_SEPARATOR, "/")
        } else {
            String::new()
        };
        Ok(Target {
            root: root
                .to_str()
                .ok_or("Preview paths must be valid Unicode")?
                .into(),
            entry,
            virtual_doc: virtual_doc.map(|doc| doc.id),
            temporary,
        })
    }
    #[cfg(target_arch = "wasm32")]
    fn resolve(
        &self,
        workspace: &Workspace,
        language: &str,
        _project: Option<&str>,
    ) -> Result<Target, String> {
        if workspace
            .active()
            .is_some_and(|doc| language == "PHP" || doc.name.to_ascii_lowercase().ends_with(".php"))
        {
            return Err("PHP preview needs a desktop PHP server; PHP source is not executed in the browser edition.".into());
        }
        if let Some(doc) = workspace.active().filter(|doc| html(doc, language)) {
            return Ok(Target {
                root: String::new(),
                entry: doc
                    .key
                    .clone()
                    .unwrap_or_else(|| format!("__jotta_text_unsaved_{}.html", doc.id)),
                virtual_doc: Some(doc.id),
            });
        }
        if let Some(old) = &self.target {
            return Ok(Target {
                root: old.root.clone(),
                entry: old.entry.clone(),
                virtual_doc: old.virtual_doc,
            });
        }
        Err("Open an HTML document to start Web Preview. PHP needs a desktop PHP server.".into())
    }
    #[cfg(not(target_arch = "wasm32"))]
    pub fn url(&self) -> Option<String> {
        let target = self.target.as_ref()?;
        let origin = self.native.as_ref()?.origin.as_ref()?;
        Some(format!("{origin}/{}", native::encode_path(&target.entry)))
    }
    pub fn poll(&mut self, workspace: &Workspace, ctx: &egui::Context) -> Option<String> {
        #[cfg(not(target_arch = "wasm32"))]
        while let Some(event) = self
            .native
            .as_ref()
            .and_then(|server| server.events.try_recv().ok())
        {
            match event {
                native::Event::Ready(origin) => {
                    if let Some(server) = self.native.as_mut() {
                        server.origin = Some(origin);
                    }
                }
                native::Event::Applied(sequence) => {
                    if let Some(server) = self.native.as_mut() {
                        server.applied = server.applied.max(sequence);
                    }
                }
                native::Event::Failed(error) => {
                    self.stop();
                    return Some(format!("Web preview failed: {error}"));
                }
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        if self.native.as_ref().is_some_and(|server| {
            server.origin.is_some()
                && server
                    .open_after
                    .is_some_and(|sequence| server.applied >= sequence)
        }) {
            if let Some(server) = self.native.as_mut() {
                server.open_after = None;
            }
            if let Some(url) = self.url() {
                native::open_url(ctx, &url);
                return Some(format!("Web preview: {url}"));
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(target) = self.target.as_mut()
            && let Some(key) = workspace
                .documents
                .iter()
                .find(|doc| Some(doc.id) == target.virtual_doc)
                .and_then(|doc| doc.key.clone())
        {
            target.entry = key;
        }
        let target = self.target.as_ref()?;
        #[cfg(target_arch = "wasm32")]
        if !browser::preview_is_open() {
            self.stop();
            ctx.request_repaint();
            return None;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
        let next = stamp(workspace);
        let now = ctx.input(|input| input.time);
        if self.stamp.as_ref() == Some(&next) || now - self.last_sent < 0.1 {
            return None;
        }
        self.sequence += 1;
        let payload = match snapshot(target, workspace, self.sequence) {
            Ok(payload) => payload,
            Err(error) => {
                self.stamp = Some(next);
                return Some(error);
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        if !self
            .native
            .as_ref()
            .is_some_and(|server| server.send(payload))
        {
            return None;
        }
        #[cfg(target_arch = "wasm32")]
        browser::update_preview(&payload);
        self.stamp = Some(next);
        self.last_sent = now;
        None
    }
}
impl Drop for Preview {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::{
        io::{Read, Write},
        net::TcpStream,
        time::{Duration, Instant},
    };

    fn get(url: &str) -> String {
        let (host, path) = url
            .strip_prefix("http://")
            .unwrap()
            .split_once('/')
            .unwrap();
        let mut stream = TcpStream::connect(host).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        write!(
            stream,
            "GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
        )
        .unwrap();
        let mut output = String::new();
        stream.read_to_string(&mut output).unwrap();
        output
    }
    fn wait(
        preview: &mut Preview,
        workspace: &Workspace,
        ctx: &egui::Context,
        started: Instant,
        predicate: impl Fn(&Preview) -> bool,
    ) {
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            let _ = ctx.run(
                egui::RawInput {
                    time: Some(started.elapsed().as_secs_f64()),
                    ..Default::default()
                },
                |ctx| {
                    if let Some(message) = preview.poll(workspace, ctx) {
                        assert!(!message.contains("failed"), "{message}");
                    }
                },
            );
            if predicate(preview) {
                return;
            }
            assert!(Instant::now() < deadline, "Preview update timed out");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    #[test]
    #[ignore = "requires localhost sockets; scripts/check-rust.sh runs this integration test"]
    fn live_buffers_undo_discard_save_as_and_shutdown_preserve_source_files() {
        let directory = tempfile::tempdir().unwrap();
        let canonical = directory.path().canonicalize().unwrap();
        let root = canonical.to_str().unwrap();
        let originals = [
            ("página sample.html", "<h1>Saved</h1>"),
            ("style.css", "body{color:black}"),
            ("app.js", "console.log('saved')"),
        ];
        for (name, text) in originals {
            std::fs::write(directory.path().join(name), text).unwrap();
        }
        let mut workspace = Workspace::default();
        let css = workspace.open(
            "style.css".into(),
            Some(canonical.join("style.css").to_str().unwrap().into()),
            originals[1].1,
        );
        workspace
            .active_mut()
            .unwrap()
            .replace(0..0, "/* unsaved */");
        let js = workspace.open(
            "app.js".into(),
            Some(canonical.join("app.js").to_str().unwrap().into()),
            originals[2].1,
        );
        workspace
            .active_mut()
            .unwrap()
            .replace(0..0, "// unsaved\n");
        workspace.open(
            originals[0].0.into(),
            Some(canonical.join(originals[0].0).to_str().unwrap().into()),
            originals[0].1,
        );
        let length = workspace.active().unwrap().len_chars();
        workspace
            .active_mut()
            .unwrap()
            .replace(0..length, "<h1>Unsaved é</h1>");
        let ctx = egui::Context::default();
        let started = Instant::now();
        let mut preview = Preview::default();
        preview.open(&workspace, "HTML", Some(root), &ctx).unwrap();
        wait(&mut preview, &workspace, &ctx, started, |preview| {
            preview.url().is_some()
        });
        let url = preview.url().unwrap();
        assert!(url.ends_with("p%C3%A1gina%20sample.html"));
        assert!(get(&url).contains("Unsaved é"));
        let origin = preview
            .native
            .as_ref()
            .unwrap()
            .origin
            .as_ref()
            .unwrap()
            .clone();
        assert!(get(&format!("{origin}/style.css")).contains("/* unsaved */"));
        assert!(get(&format!("{origin}/app.js")).contains("// unsaved"));
        let length = workspace.active().unwrap().len_chars();
        workspace
            .active_mut()
            .unwrap()
            .replace(0..length, "<h1>Typed live</h1>");
        wait(&mut preview, &workspace, &ctx, started, |_| {
            get(&url).contains("Typed live")
        });
        workspace.active_mut().unwrap().undo();
        wait(&mut preview, &workspace, &ctx, started, |_| {
            get(&url).contains("Unsaved é")
        });
        workspace.close(css);
        wait(&mut preview, &workspace, &ctx, started, |_| {
            get(&format!("{origin}/style.css")).ends_with("body{color:black}")
        });
        workspace.new_document();
        workspace
            .active_mut()
            .unwrap()
            .replace(0..0, "<h1>Untitled</h1>");
        preview.open(&workspace, "HTML", Some(root), &ctx).unwrap();
        let virtual_url = preview.url().unwrap();
        wait(&mut preview, &workspace, &ctx, started, |_| {
            get(&virtual_url).contains("Untitled")
        });
        assert!(workspace.active().unwrap().key.is_none());
        // Saving an untitled buffer must keep its already-open preview alive.
        let saved = directory.path().join("saved.html");
        let doc = workspace.active_mut().unwrap();
        std::fs::write(&saved, doc.text()).unwrap();
        doc.key = Some(saved.to_str().unwrap().into());
        doc.name = "saved.html".into();
        doc.mark_saved(doc.revision());
        let length = doc.len_chars();
        doc.replace(0..length, "<h1>After Save As</h1>");
        wait(&mut preview, &workspace, &ctx, started, |_| {
            get(&virtual_url).contains("After Save As")
        });
        for (name, text) in originals {
            assert_eq!(
                std::fs::read_to_string(directory.path().join(name)).unwrap(),
                text
            );
        }
        assert!(
            workspace
                .documents
                .iter()
                .find(|doc| doc.id == js)
                .unwrap()
                .is_dirty()
        );
        preview.stop();
        assert!(!preview.running());
        assert!(TcpStream::connect(origin.strip_prefix("http://").unwrap()).is_err());
    }
    #[test]
    fn snapshots_ignore_php_buffers_and_paths_outside_the_root() {
        let directory = tempfile::tempdir().unwrap();
        // Match native document keys, including the verbatim path prefix on Windows.
        let root = directory.path().canonicalize().unwrap();
        let mut workspace = Workspace::default();
        workspace.open(
            "outside.html".into(),
            Some(
                root.with_extension("other")
                    .join("outside.html")
                    .to_str()
                    .unwrap()
                    .into(),
            ),
            "private",
        );
        workspace.active_mut().unwrap().replace(0..0, "dirty");
        workspace.open(
            "index.php".into(),
            Some(root.join("index.php").to_str().unwrap().into()),
            "<?php echo 'saved';",
        );
        workspace
            .active_mut()
            .unwrap()
            .replace(0..0, "// never execute this buffer\n");
        let preview = Preview::default();
        let target = preview
            .resolve(&workspace, "PHP", Some(directory.path().to_str().unwrap()))
            .unwrap();
        let payload: serde_json::Value =
            serde_json::from_str(&snapshot(&target, &workspace, 1).unwrap()).unwrap();
        assert_eq!(payload["files"], serde_json::json!({}));
        assert_eq!(target.entry, "index.php");
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        process::{Command, Stdio},
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
            mpsc,
        },
        time::{Duration, Instant},
    };
    pub enum Event {
        Ready(String),
        Applied(u64),
        Failed(String),
    }
    pub struct Server {
        pub origin: Option<String>,
        pub events: mpsc::Receiver<Event>,
        pub open_after: Option<u64>,
        pub applied: u64,
        sender: Option<mpsc::SyncSender<String>>,
        cancel: Arc<AtomicBool>,
        worker: Option<std::thread::JoinHandle<()>>,
    }
    pub fn encode_path(path: &str) -> String {
        path.bytes()
            .map(|byte| {
                if byte.is_ascii_alphanumeric() || b"-._~/".contains(&byte) {
                    (byte as char).to_string()
                } else {
                    format!("%{byte:02X}")
                }
            })
            .collect()
    }
    pub fn open_url(ctx: &egui::Context, url: &str) {
        #[cfg(not(test))]
        if let Some(helper) = std::env::var_os("LITEFRONT_PREVIEW_BROWSER") {
            let _ = Command::new(helper)
                .args(["uri", url])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn();
            return;
        }
        ctx.open_url(egui::OpenUrl::new_tab(url));
    }
    impl Server {
        pub fn start(
            root: &str,
            entry: &str,
            initial: String,
            sequence: u64,
            ctx: egui::Context,
        ) -> Self {
            let (sender, commands) = mpsc::sync_channel(1);
            let (events, receiver) = mpsc::channel();
            let cancel = Arc::new(AtomicBool::new(false));
            let stopped = cancel.clone();
            let root = root.to_owned();
            let entry = entry.to_owned();
            let worker = std::thread::spawn(move || {
                let result = run(
                    &root,
                    &entry,
                    initial,
                    commands,
                    stopped.clone(),
                    events.clone(),
                    ctx.clone(),
                );
                if !stopped.load(Ordering::Relaxed) {
                    let _ = events.send(Event::Failed(
                        result
                            .err()
                            .unwrap_or_else(|| "The preview server stopped.".into()),
                    ));
                    ctx.request_repaint();
                }
            });
            Self {
                origin: None,
                events: receiver,
                open_after: Some(sequence),
                applied: 0,
                sender: Some(sender),
                cancel,
                worker: Some(worker),
            }
        }
        pub fn send(&self, payload: String) -> bool {
            self.sender
                .as_ref()
                .is_some_and(|sender| sender.try_send(payload).is_ok())
        }
    }
    impl Drop for Server {
        fn drop(&mut self) {
            self.cancel.store(true, Ordering::Relaxed);
            self.sender = None;
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }
    fn run(
        root: &str,
        entry: &str,
        initial: String,
        commands: mpsc::Receiver<String>,
        cancel: Arc<AtomicBool>,
        events: mpsc::Sender<Event>,
        ctx: egui::Context,
    ) -> Result<(), String> {
        let directory = crate::formatter::directory()?;
        let mut command =
            Command::new(directory.join(if cfg!(windows) { "node.exe" } else { "node" }));
        command
            .args([
                directory.join("preview.mjs").as_os_str(),
                std::ffi::OsStr::new(root),
                std::ffi::OsStr::new(entry),
                std::ffi::OsStr::new(""),
                std::ffi::OsStr::new("--editor"),
            ])
            .env_remove("NODE_OPTIONS")
            .env_remove("NODE_PATH")
            .env(
                "LITEFRONT_PREVIEW_PORT",
                if cfg!(test) {
                    "0".into()
                } else {
                    std::env::var("LITEFRONT_PREVIEW_PORT").unwrap_or_else(|_| "0".into())
                },
            )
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
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let writing_cancel = cancel.clone();
        let writing_done = Arc::new(AtomicBool::new(false));
        let done = writing_done.clone();
        let writer = std::thread::spawn(move || {
            let write = |input: &mut std::process::ChildStdin, text: &str| {
                input.write_all(text.as_bytes())?;
                input.write_all(b"\n")
            };
            if write(&mut input, &initial).is_err() {
                return;
            }
            while !writing_cancel.load(Ordering::Relaxed) && !done.load(Ordering::Relaxed) {
                match commands.recv_timeout(Duration::from_millis(50)) {
                    Ok(payload) => {
                        if write(&mut input, &payload).is_err() {
                            break;
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    Err(mpsc::RecvTimeoutError::Timeout) => (),
                }
            }
        });
        let listening = Arc::new(AtomicBool::new(false));
        let ready_flag = listening.clone();
        let ready = std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if line.len() > 32768 {
                    continue;
                }
                if let Some(rest) = line.trim().strip_prefix("http://127.0.0.1:")
                    && let Some(port) = rest
                        .split('/')
                        .next()
                        .and_then(|port| port.parse::<u16>().ok())
                    && port != 0
                {
                    ready_flag.store(true, Ordering::Relaxed);
                    let _ = events.send(Event::Ready(format!("http://127.0.0.1:{port}")));
                } else if let Ok(value) = serde_json::from_str::<serde_json::Value>(&line)
                    && let Some(sequence) = value.get("applied").and_then(|value| value.as_u64())
                {
                    let _ = events.send(Event::Applied(sequence));
                }
                ctx.request_repaint();
            }
        });
        let errors = std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = stderr.take(65536).read_to_end(&mut bytes);
            String::from_utf8_lossy(&bytes).into_owned()
        });
        let started = Instant::now();
        let mut shutdown = None;
        let status = loop {
            if cancel.load(Ordering::Relaxed) {
                let when = shutdown.get_or_insert_with(Instant::now);
                if when.elapsed() > Duration::from_millis(750) {
                    let _ = child.kill();
                }
            }
            match child.try_wait() {
                Ok(Some(status)) => break Ok(status),
                Ok(None) => (),
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err(error.to_string());
                }
            }
            if started.elapsed() > Duration::from_secs(10) && !cancel.load(Ordering::Relaxed) {
                // Startup is also bounded when a very large project is being scanned.
                // Once the first URL is emitted, startup has completed.
                if !listening.load(Ordering::Relaxed) {
                    let _ = child.kill();
                    let _ = child.wait();
                    break Err("Preview startup timed out.".into());
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        writing_done.store(true, Ordering::Relaxed);
        let _ = ready.join();
        // Closing the child releases a blocked write, including during shutdown.
        drop(child);
        let _ = writer.join();
        let diagnostics = errors.join().unwrap_or_default();
        let status = status?;
        if status.success() {
            Ok(())
        } else {
            Err(if diagnostics.is_empty() {
                "Could not start the preview server.".into()
            } else {
                diagnostics.chars().take(2000).collect()
            })
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod browser {
    #[wasm_bindgen::prelude::wasm_bindgen(module = "/src/browser.js")]
    extern "C" {
        pub fn open_preview(payload: &str);
        pub fn update_preview(payload: &str);
        pub fn close_preview();
        pub fn preview_is_open() -> bool;
    }
}
