use dict_core::{Engine, Error, Result, Source, Store, Vfs};
use dict_host::{Host, HostExt};
use serde_json::Value;
use std::{path::PathBuf, sync::Arc};
use tauri::{async_runtime::spawn_blocking, http, Manager, State, WebviewWindow, Wry};

struct Files(Host<Wry>);
impl Vfs for Files {
    fn list(&self, quick: bool) -> Vec<(String, u64)> {
        self.0.list(quick).unwrap_or_default()
    }
    fn open(&self, path: &str) -> Result<Source> {
        Ok(Arc::new(self.0.open(path).map_err(Error::Io)?))
    }
}

struct Cache(PathBuf);
impl Store for Cache {
    fn get(&self, name: &str) -> Option<Source> {
        Some(Arc::new(std::fs::File::open(self.0.join(name)).ok()?))
    }
    fn put(&self, name: &str, data: &[u8]) -> Result<()> {
        // Through a temporary file: the app may be killed at any moment.
        let tmp = self.0.join(format!("{name}.tmp"));
        std::fs::write(&tmp, data)?;
        Ok(std::fs::rename(tmp, self.0.join(name))?)
    }
    fn remove(&self, name: &str) {
        let _ = std::fs::remove_file(self.0.join(name));
    }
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
    on_host(window, move |h, _| paths.iter().try_for_each(|p| h.delete(p))).await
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
#[tauri::command]
async fn volume_keys(window: WebviewWindow, on: bool) -> Answer<()> {
    on_host(window, move |h, _| h.volume_keys(on)).await
}
#[tauri::command]
async fn open_main(window: WebviewWindow, word: String) -> Answer<()> {
    on_host(window, move |h, w| h.open_main(w, &word)).await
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
    let font = known.then(|| host.system_font(key).ok().flatten()).flatten();
    let answer = match font.and_then(|(path, mime)| Some((std::fs::read(path).ok()?, mime))) {
        // The address has the id of the font in it and changes together with it.
        Some((data, mime)) => base.header("Content-Type", mime).header("Cache-Control", "max-age=86400").body(data),
        None => base.status(404).body(Vec::new()),
    };
    answer.unwrap_or_default()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "android")]
    let builder = builder.invoke_system(include_str!("bridge.js"));
    builder
        .plugin(dict_host::init())
        .register_asynchronous_uri_scheme_protocol("dict", |ctx, request, responder| {
            let path = request.uri().path_and_query().map_or("", |p| p.as_str()).to_string();
            let clean = path.split('?').next().unwrap_or("").trim_start_matches('/');
            if let Some(key) = clean.strip_prefix("sysfont/") {
                let key = key.to_string();
                let host = ctx.app_handle().host().inner().clone();
                spawn_blocking(move || responder.respond(answer_sysfont(&host, &key)));
                return;
            }
            let Some(engine) = ctx.app_handle().try_state::<Arc<Engine>>() else { return };
            let engine = engine.inner().clone();
            spawn_blocking(move || {
                responder.respond(answer(&engine, &path));
            });
        })
        .setup(|app| {
            let dir = app.path().app_data_dir()?.join("index");
            std::fs::create_dir_all(&dir)?;
            let files = Files(app.host().inner().clone());
            app.manage(Arc::new(Engine::new(Arc::new(files), Arc::new(Cache(dir)))));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            call, add_folder, folders, forget_folder, delete_files, speak, open_url, picture, paste, copy, share, language_names, save, take_query, theme, popup_full,
            dock, volume_keys, open_main, close
        ])
        .build(tauri::generate_context!())
        .expect("the app could not start")
        .run(|_app, _event| {
            #[cfg(target_os = "android")]
            match _event {
                // The popup, or the app itself after the popup: each has a window of its own.
                tauri::RunEvent::ActivityRequested { activity_id, .. } => {
                    let label = format!("activity{activity_id}");
                    let made = tauri::WebviewWindowBuilder::new(_app, label, tauri::WebviewUrl::default()).activity_id(activity_id).build();
                    if let Err(e) = made {
                        eprintln!("no window for the activity: {e}");
                    }
                }
                // Stay in memory, so that the next popup opens at once.
                tauri::RunEvent::ExitRequested { api, .. } => api.prevent_exit(),
                _ => {}
            }
        });
}
