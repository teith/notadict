use dict_core::{Draft, Engine, Error, Look, Result, Source, Store, Vfs};
use dict_host::{Files, Host, HostExt};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc}, time::Duration};
use tauri::{async_runtime::spawn_blocking, http, AppHandle, Manager, State, WebviewWindow, WebviewWindowBuilder, Wry};

#[cfg(target_os = "android")]
mod android;

struct Folders(Arc<Files>);
impl Vfs for Folders {
    fn list(&self, how: Look) -> Vec<(String, u64)> {
        match how {
            Look::Known => self.0.known(),
            Look::Changed => self.0.look(false),
            Look::All => self.0.look(true),
        }
    }
    fn find(&self, path: &str) -> Option<Option<(String, u64)>> {
        self.0.find(path)
    }
    fn open(&self, path: &str) -> Result<Source> {
        Ok(Arc::new(self.0.open(path).map_err(Error::Io)?))
    }
    fn changed(&self, path: &str) -> Option<i64> {
        self.0.changed(path)
    }
    fn whole(&self) -> bool {
        self.0.whole()
    }
}

struct Cache(PathBuf);
impl Store for Cache {
    fn get(&self, name: &str) -> Option<Source> {
        Some(Arc::new(std::fs::File::open(self.0.join(name)).ok()?))
    }
    fn put(&self, name: &str, data: &[u8]) -> Result<()> {
        self.write(name, &mut |out| Ok(out.write_all(data)?))
    }
    fn write(&self, name: &str, fill: &mut dyn FnMut(&mut dyn Draft) -> Result<()>) -> Result<()> {
        // Through a temporary file: the app may be killed at any moment.
        let tmp = self.0.join(format!("{name}.tmp"));
        let done = std::fs::File::create(&tmp).map_err(Error::Io).and_then(|mut f| fill(&mut f)).and_then(|()| Ok(std::fs::rename(&tmp, self.0.join(name))?));
        if done.is_err() {
            // Half a file only makes a full disk fuller.
            let _ = std::fs::remove_file(tmp);
        }
        done
    }
    fn remove(&self, name: &str) {
        // It may have been killed right then.
        for file in [name, &format!("{name}.tmp")] {
            let _ = std::fs::remove_file(self.0.join(file));
        }
    }
    fn names(&self) -> Vec<String> {
        std::fs::read_dir(&self.0).into_iter().flatten().filter_map(|e| e.ok()?.file_name().into_string().ok()).collect()
    }
    fn size(&self, name: &str) -> u64 {
        std::fs::metadata(self.0.join(name)).map_or(0, |m| m.len())
    }
    /// Desktops have swap files, and they close nothing.
    #[cfg(target_os = "android")]
    fn free(&self) -> Option<u64> {
        // Where nobody can tell, better slowly than not at all.
        Some(std::fs::read_to_string("/proc/meminfo").map_or(0, |text| free_memory(&text)))
    }
    #[cfg(target_os = "android")]
    fn give_back(&self) {
        android::give_back();
    }
    #[cfg(target_os = "android")]
    fn scratch(&self) -> std::io::Result<Arc<dyn dict_core::Scratch>> {
        static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let path = self.0.join(format!("sort{}.tmp", MADE.fetch_add(1, Ordering::Relaxed)));
        let file = std::fs::File::options().read(true).write(true).create(true).truncate(true).open(&path)?;
        // Without a name it lives only as long as it is open.
        std::fs::remove_file(path)?;
        Ok(Arc::new(file))
    }
}

/// What the system could give without closing anything, from `/proc/meminfo`.
#[cfg(any(target_os = "android", test))]
fn free_memory(text: &str) -> u64 {
    let of = |name: &str| {
        let line = text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(':'))?;
        Some(line.trim().split(' ').next()?.parse::<u64>().ok()? << 10)
    };
    // Kernels before 3.14 leave the sum to us.
    of("MemAvailable").unwrap_or_else(|| ["MemFree", "Cached"].iter().filter_map(|n| of(n)).sum())
}
#[cfg(test)]
#[test]
fn memory_of_old_and_new_kernels() {
    let old = "MemTotal:        2000 kB\nMemFree:           10 kB\nBuffers:            1 kB\nCached:            20 kB\nSwapCached:       500 kB\n";
    assert_eq!(free_memory(old), 30 << 10);
    assert_eq!(free_memory(&format!("{old}MemAvailable:    900 kB\n")), 900 << 10);
    assert_eq!(free_memory(""), 0);
}

/// `dir` is for indexes and settings.
fn new_engine(files: Arc<Files>, dir: PathBuf) -> Arc<Engine> {
    let _ = std::fs::create_dir_all(&dir);
    Arc::new(Engine::new(Arc::new(Folders(files)), Arc::new(Cache(dir))))
}

type Answer<T> = std::result::Result<T, String>;

/// Runs something slow away from the threads that serve the interface.
async fn on_host<T: Send + 'static>(w: WebviewWindow, f: impl FnOnce(&Host<Wry>, &WebviewWindow) -> Answer<T> + Send + 'static) -> Answer<T> {
    spawn_blocking(move || f(w.host().inner(), &w)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn call(engine: State<'_, Arc<Engine>>, method: String, args: Value) -> Answer<Value> {
    let engine = engine.inner().clone();
    spawn_blocking(move || engine.call(&method, &args)).await.map_err(|e| e.to_string())?
}
#[tauri::command]
async fn add_folder(window: WebviewWindow) -> Answer<bool> {
    on_host(window, |h, w| h.add_folder(w)).await
}
#[tauri::command]
async fn folders(window: WebviewWindow) -> Answer<Value> {
    on_host(window, |h, _| h.folders()).await
}
#[tauri::command]
async fn forget_folder(window: WebviewWindow, id: String) -> Answer<()> {
    on_host(window, move |h, _| h.forget_folder(&id)).await
}
/// Deletes dictionaries from the user's folder for good. The interface asks first.
#[tauri::command]
async fn delete_files(window: WebviewWindow, paths: Vec<String>) -> Answer<()> {
    on_host(window, move |h, _| paths.iter().try_for_each(|p| h.files().delete(p))).await
}
/// Where a dictionary is, as file managers show it.
#[tauri::command]
async fn place(window: WebviewWindow, path: String) -> Answer<Option<String>> {
    on_host(window, move |h, _| Ok(h.files().place(&path))).await
}
/// Shows the folder of a dictionary in the file manager.
#[tauri::command]
async fn open_folder(window: WebviewWindow, path: String) -> Answer<bool> {
    on_host(window, move |h, w| h.open_folder(w, &path)).await
}
#[tauri::command]
async fn speak(window: WebviewWindow, text: String, lang: String) -> Answer<()> {
    on_host(window, move |h, _| h.speak(&text, &lang)).await
}
#[tauri::command]
async fn open_url(window: WebviewWindow, url: String) -> Answer<()> {
    if !["http://", "https://", "mailto:"].iter().any(|s| url.starts_with(s)) {
        return Err("only web links can be opened".into());
    }
    on_host(window, move |h, w| h.open_url(w, &url)).await
}
/// A picture that an article links to, in base64.
#[tauri::command]
async fn picture(window: WebviewWindow, url: String) -> Answer<String> {
    if !url.starts_with("https://") {
        return Err("only https".into());
    }
    on_host(window, move |h, _| h.picture(&url)).await
}
/// A step on the way to a new version of the app.
#[tauri::command]
async fn update(window: WebviewWindow, step: String) -> Answer<Value> {
    on_host(window, move |h, w| h.update(w, &step)).await
}
#[tauri::command]
async fn paste(window: WebviewWindow) -> Answer<String> {
    on_host(window, |h, w| h.paste(w)).await
}
#[tauri::command]
async fn copy(window: WebviewWindow, text: String) -> Answer<()> {
    on_host(window, move |h, w| h.copy(w, &text)).await
}
#[tauri::command]
async fn share(window: WebviewWindow, title: String, text: String) -> Answer<bool> {
    on_host(window, move |h, w| h.share(w, &title, &text)).await
}
#[tauri::command]
async fn language_names(window: WebviewWindow, codes: Vec<String>, lang: String) -> Answer<Value> {
    on_host(window, move |h, _| h.language_names(&codes, &lang)).await
}
#[tauri::command]
async fn save(window: WebviewWindow, name: String, text: String) -> Answer<bool> {
    on_host(window, move |h, w| h.save(w, &name, &text)).await
}
#[tauri::command]
async fn take_query(window: WebviewWindow) -> Answer<Value> {
    on_host(window, |h, w| h.take_query(w)).await
}
/// The page has drawn what it began with.
#[tauri::command]
async fn shown(window: WebviewWindow) -> Answer<()> {
    on_host(window, |h, w| {
        // On Android it is done from Java, with less weight than what the reader does.
        #[cfg(not(target_os = "android"))]
        {
            let engine = w.state::<Arc<Engine>>().inner().clone();
            engine.wake();
            std::thread::spawn(move || engine.tidy());
        }
        h.shown(w)
    })
    .await
}
/// What the next start shows until there is a page, see Sketch.kt. Empty when nothing would be right.
#[tauri::command]
async fn cover(window: WebviewWindow, name: String, text: String) -> Answer<()> {
    if !["day", "night", "word-day", "word-night"].contains(&&*name) {
        return Err("no such cover".into());
    }
    on_host(window, move |_, w| {
        let cache = Cache(w.path().app_cache_dir().map_err(|e| e.to_string())?);
        let name = format!("cover-{name}");
        if text.is_empty() {
            cache.remove(&name);
            return Ok(());
        }
        cache.put(&name, text.as_bytes()).map_err(|e| e.to_string())
    })
    .await
}
#[tauri::command]
async fn theme(window: WebviewWindow, dark: bool, color: String) -> Answer<()> {
    on_host(window, move |h, w| h.theme(w, dark, &color)).await
}
#[tauri::command]
async fn popup_full(window: WebviewWindow, full: bool) -> Answer<()> {
    on_host(window, move |h, _| h.popup_full(full)).await
}
#[tauri::command]
async fn dock(window: WebviewWindow, top: bool, smooth: bool) -> Answer<()> {
    on_host(window, move |h, w| h.dock(w, top, smooth)).await
}
/// The page has a field ready for typing.
#[tauri::command]
async fn keyboard(window: WebviewWindow) -> Answer<()> {
    on_host(window, |h, w| h.keyboard(w)).await
}
#[tauri::command]
async fn reading(window: WebviewWindow, word: String, tab: u32) -> Answer<()> {
    on_host(window, move |h, w| h.reading(w, &word, tab)).await
}
#[tauri::command]
async fn follow(window: WebviewWindow, on: bool) -> Answer<()> {
    on_host(window, move |h, _| h.follow(on)).await
}

#[tauri::command]
async fn volume_keys(window: WebviewWindow, on: bool) -> Answer<()> {
    on_host(window, move |h, _| h.volume_keys(on)).await
}
/// A short vibration under the finger.
#[tauri::command]
async fn tick(window: WebviewWindow, power: u8) -> Answer<()> {
    on_host(window, move |h, _| h.tick(power)).await
}
#[tauri::command]
async fn busy(window: WebviewWindow, work: Value) -> Answer<bool> {
    on_host(window, move |h, w| h.busy(w, work)).await
}
#[tauri::command]
async fn ask_to_tell(window: WebviewWindow) -> Answer<()> {
    on_host(window, |h, w| h.ask_to_tell(w)).await
}
#[tauri::command]
async fn open_main(window: WebviewWindow, word: String) -> Answer<()> {
    on_host(window, move |h, w| h.open_main(w, &word)).await
}
#[tauri::command]
async fn pin(window: WebviewWindow, group: String, name: String, letters: String) -> Answer<bool> {
    on_host(window, move |h, w| h.pin(w, &group, &name, &letters)).await
}
#[tauri::command]
async fn keep_pins(window: WebviewWindow, names: Value, gone: String) -> Answer<()> {
    on_host(window, move |h, _| h.keep_pins(names, &gone)).await
}
#[tauri::command]
async fn close(window: WebviewWindow) -> Answer<()> {
    on_host(window, |h, w| h.close(w)).await
}

/// For what is not an article. A script could open a drawing as a page, where the
/// policy of articles does not apply, and reach the network from there.
const FILE_POLICY: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data:; sandbox";

/// Where articles and their files are served, see `convertFileSrc` in the interface.
const ORIGIN: &str = if cfg!(any(target_os = "android", windows)) { "http://dict.localhost" } else { "dict://localhost" };

fn answer(engine: &Engine, path: &str) -> http::Response<Vec<u8>> {
    let base = http::Response::builder().header("Access-Control-Allow-Origin", "*");
    let answer = match engine.serve(ORIGIN, path) {
        // The space keeps wry from adding the bridge to the app to articles on old
        // WebViews: it looks for a type that begins with "text/html".
        Some(("text/html", data)) => base.header("Content-Type", " text/html;charset=utf-8").body(data.to_vec()),
        Some((mime, data)) => {
            let charset = if mime.starts_with("text/") { ";charset=utf-8" } else { "" };
            base.header("Content-Type", format!("{mime}{charset}")).header("Cache-Control", "max-age=3600").header("Content-Security-Policy", FILE_POLICY).body(data.to_vec())
        }
        None => base.status(404).body(Vec::new()),
    };
    answer.unwrap_or_default()
}

/// The font of the system, so that articles and the interface can use it.
fn answer_sysfont(host: &Host<Wry>, key: &str) -> http::Response<Vec<u8>> {
    let base = http::Response::builder().header("Access-Control-Allow-Origin", "*");
    let known = matches!(key, "400" | "500" | "600" | "700" | "cyr400" | "cyr700");
    let font = known.then(|| host.system_font(key)).flatten();
    let answer = match font.and_then(|(path, mime)| Some((std::fs::read(path).ok()?, mime))) {
        // The address has the id of the font in it and changes together with it.
        Some((data, mime)) => base.header("Content-Type", mime).header("Cache-Control", "max-age=86400").body(data),
        None => base.status(404).body(Vec::new()),
    };
    answer.unwrap_or_default()
}

/// What the page would ask for before its first frame, as a script. `start` is what the host tells
/// about the window.
fn first(engine: Arc<Engine>, start: Value) -> String {
    let word = start["query"].as_str().map(str::to_string);
    let mut first = if engine.prompt(word.as_deref()) {
        engine.first(word.as_deref(), ORIGIN)
    } else {
        let (tx, rx) = mpsc::channel();
        spawn_blocking(move || tx.send(engine.first(word.as_deref(), ORIGIN)));
        // After an update it may take long. Then the page draws itself without that and asks.
        rx.recv_timeout(Duration::from_millis(150)).unwrap_or_else(|_| json!({}))
    };
    first["start"] = start;
    // Neither a tag nor what older browsers take for the end of a line.
    first.to_string().replace('<', "\\u003c").replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029")
}

/// Finds a file for a page. On Android the browser asks for it on a thread that can do nothing
/// else until it is there. Elsewhere that is the thread of the windows.
fn find(f: impl FnOnce() + Send + 'static) {
    #[cfg(target_os = "android")]
    android::guard(f);
    #[cfg(not(target_os = "android"))]
    spawn_blocking(f);
}

/// A program of the graphics chip takes several milliseconds to build, and a new process has none.
/// So its first page begins with one of each thing that the first screens consist of, and the
/// programs are built while the page still reads its script. Nobody sees that behind the cover
/// that Android draws, see Cover.kt.
const SAMPLE: &str = include_str!("sample.html");
/// Before the first text a process looks into every font of the system, and a slow phone needs a good part
/// of a second for that. So another thread measures a letter while the page still reads its script.
const FONTS: &str = "<script>try{window.OffscreenCanvas&&new Worker(\"data:text/javascript,new OffscreenCanvas(1,1).getContext('2d').measureText('A');close()\")}catch(e){}</script>";
static NEW: AtomicBool = AtomicBool::new(cfg!(target_os = "android"));

/// Every window is made here.
fn open(app: &AppHandle, window: &str, builder: WebviewWindowBuilder<'_, Wry, AppHandle>) {
    let (handle, label) = (app.clone(), window.to_string());
    let builder = builder.on_web_resource_request(move |_, response| {
        if !response.headers().get("Content-Type").is_some_and(|t| t.as_bytes().starts_with(b"text/html")) {
            return;
        }
        let page = String::from_utf8_lossy(response.body());
        // Before the first script that stands in the page itself. Files have been asked for by then, see vite.config.ts.
        let Some((head, body)) = page.find("<script>").map(|at| page.split_at(at)) else { return };
        let Some(start) = handle.host().start(&label) else { return };
        let first = first(handle.state::<Arc<Engine>>().inner().clone(), start);
        let (fonts, sample) = if NEW.swap(false, Ordering::Relaxed) { (FONTS, SAMPLE) } else { ("", "") };
        let app = "<div id=\"app\"></div>";
        let body = body.replacen(app, &[app, sample].concat(), 1);
        *response.body_mut() = [head, fonts, "<script>window.first=", &first, "</script>", &body].concat().into_bytes().into();
    });
    // The user may have closed it meanwhile.
    if let Err(e) = builder.build() {
        eprintln!("no window: {e}");
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "android")]
    android::threads();
    let (context, builder) = (tauri::generate_context!(), tauri::Builder::default());
    #[cfg(target_os = "android")]
    let builder = builder.invoke_system(include_str!("bridge.js"));
    #[cfg(target_os = "android")]
    let deputy = android::Deputy::new();
    builder
        .plugin(dict_host::init())
        .register_asynchronous_uri_scheme_protocol("dict", |ctx, request, responder| {
            let path = request.uri().path_and_query().map_or("", |p| p.as_str()).to_string();
            let clean = path.split('?').next().unwrap_or("").trim_start_matches('/');
            if let Some(key) = clean.strip_prefix("sysfont/") {
                let key = key.to_string();
                let host = ctx.app_handle().host().inner().clone();
                find(move || responder.respond(answer_sysfont(&host, &key)));
                return;
            }
            let Some(engine) = ctx.app_handle().try_state::<Arc<Engine>>() else { return };
            let engine = engine.inner().clone();
            find(move || responder.respond(answer(&engine, &path)));
        })
        .setup(move |app| {
            #[cfg(target_os = "android")]
            app.manage(android::ENGINE.wait().clone());
            #[cfg(not(target_os = "android"))]
            app.manage(new_engine(app.host().files(), app.path().app_data_dir()?.join("index")));
            let config = &app.config().app.windows[0];
            let builder = WebviewWindowBuilder::from_config(app.handle(), config)?;
            // So far the main thread was not needed.
            #[cfg(target_os = "android")]
            let builder = match android::drawn(None) {
                Some(id) => builder.activity_id(id),
                None => builder,
            };
            #[cfg(target_os = "android")]
            if let Some(deputy) = deputy {
                deputy.leave(app.host().inner());
            }
            open(app.handle(), &config.label, builder);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            call, add_folder, folders, forget_folder, delete_files, place, open_folder, speak, open_url, picture, update, paste, copy, share, language_names, save, take_query, shown, cover, theme, popup_full,
            dock, keyboard, reading, follow, volume_keys, tick, busy, ask_to_tell, open_main, pin, keep_pins, close
        ])
        .build(context)
        .expect("the app could not start")
        .run(|_app, _event| {
            #[cfg(target_os = "android")]
            match _event {
                // The popup, or the app itself after the popup: each has a window of its own.
                tauri::RunEvent::ActivityRequested { activity_id, .. } if activity_id != android::GUEST => {
                    let app = _app.clone();
                    spawn_blocking(move || {
                        android::drawn(Some(activity_id));
                        let label = format!("activity{activity_id}");
                        let builder = WebviewWindowBuilder::new(&app, &label, tauri::WebviewUrl::default()).activity_id(activity_id);
                        open(&app, &label, builder);
                    });
                }
                // Stay in memory, so that the next popup opens at once.
                tauri::RunEvent::ExitRequested { api, .. } => api.prevent_exit(),
                _ => {}
            }
        });
}
