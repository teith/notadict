//! Folders come from the system picker, so the app needs no storage permission.

use crate::folders::{folder_id, real_path, Entry, Folders, System};
use jni::{
    objects::{GlobalRef, JClass, JString, JValue},
    JNIEnv, JavaVM,
};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use std::{
    fs::File,
    io,
    os::fd::FromRawFd,
    path::PathBuf,
    sync::{atomic::{AtomicBool, Ordering}, Arc, Mutex, MutexGuard, OnceLock, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{plugin::{PluginApi, PluginHandle}, AppHandle, Runtime, WebviewWindow};

/// The class dict.host.Direct: unlike commands of the plugin, its methods do not wait for the
/// main thread, which is busy with the window when the dictionaries are wanted first.
struct Direct {
    vm: JavaVM,
    class: GlobalRef,
}
impl Direct {
    /// What goes wrong in Java comes back as text.
    fn call<T>(&self, f: impl FnOnce(&mut JNIEnv, &GlobalRef) -> jni::errors::Result<T>) -> Result<T, String> {
        // Java knows the thread until it ends, for one thread opens many files.
        let mut env = self.vm.attach_current_thread_permanently().map_err(|e| e.to_string())?;
        env.with_local_frame(8, |env| f(env, &self.class)).map_err(|e| {
            let told = env.exception_occurred().and_then(|told| {
                env.exception_clear()?;
                let mut text: JString = env.call_method(&told, "getMessage", "()Ljava/lang/String;", &[])?.l()?.into();
                if text.is_null() {
                    text = env.call_method(&told, "toString", "()Ljava/lang/String;", &[])?.l()?.into();
                }
                let text = env.get_string(&text)?.into();
                Ok(text)
            });
            told.unwrap_or_else(|_| e.to_string())
        })
    }
    /// For methods that take one text and return another one or null.
    fn ask(&self, method: &str, arg: &str) -> Result<Option<String>, String> {
        self.call(|env, class| {
            let arg = env.new_string(arg)?;
            let text: JString = env.call_static_method(class, method, "(Ljava/lang/String;)Ljava/lang/String;", &[JValue::from(&arg)])?.l()?.into();
            Ok(if text.is_null() { None } else { Some(env.get_string(&text)?.into()) })
        })
    }
}

impl System for Direct {
    fn roots(&self) -> Result<Vec<(String, String)>, String> {
        let all = self.ask("roots", "")?.unwrap_or_default();
        let mut parts = all.split('\0').map(str::to_string);
        Ok(std::iter::from_fn(|| parts.next().zip(parts.next())).collect())
    }
    fn changed(&self, folder: &str) -> Result<i64, String> {
        Ok(self.ask("changed", folder)?.and_then(|t| t.parse().ok()).unwrap_or(0))
    }
    fn look(&self, folder: &str) -> Result<Vec<Entry>, String> {
        let all = self.ask("look", folder)?.unwrap_or_default();
        let mut parts = all.split('\0');
        let mut out = Vec::new();
        while let (Some(name), Some(address), Some(size), Some(changed)) = (parts.next(), parts.next(), parts.next(), parts.next()) {
            // A folder has no size.
            out.push(Entry { name: name.into(), address: address.into(), size: size.parse().ok(), changed: changed.parse().unwrap_or(0) });
        }
        Ok(out)
    }
    fn is_exact(&self, folder: &str) -> bool {
        // The memory of the phone itself. A memory card may have been in a computer.
        folder.starts_with("content://com.android.externalstorage.documents/tree/primary%3A")
    }
    fn is_told_whole(&self, folder: &str) -> bool {
        // Other apps may show a cloud, and tell of its files as they come.
        folder.starts_with("content://com.android.")
    }
}

/// The files of the user. They are there before the window and the plugin.
pub struct Files {
    java: Direct,
    /// Where they are kept for the next start.
    saved: PathBuf,
    /// As they were seen last.
    folders: Mutex<Option<Arc<Folders>>>,
    /// Whether the last look saw everything.
    whole: AtomicBool,
}
static FILES: OnceLock<Arc<Files>> = OnceLock::new();

impl Files {
    /// To be called from Java, with the class dict.host.Direct and the folder for caches.
    pub fn begin(env: &JNIEnv, direct: &JClass, cache: PathBuf) -> jni::errors::Result<Arc<Files>> {
        let java = Direct { vm: env.get_java_vm()?, class: env.new_global_ref(direct)? };
        Ok(FILES.get_or_init(|| Arc::new(Files { java, saved: cache.join("files.json"), folders: Mutex::default(), whole: AtomicBool::new(false) })).clone())
    }

    fn seen(&self) -> MutexGuard<'_, Option<Arc<Folders>>> {
        self.folders.lock().unwrap_or_else(PoisonError::into_inner)
    }
    /// As they were the last time: asking the system is slow, and a start cannot wait.
    fn folders(&self) -> Arc<Folders> {
        let saved = || serde_json::from_slice(&std::fs::read(&self.saved).ok()?).ok();
        // Several dictionaries may be opened at once, and one of them reads it for all.
        self.seen().get_or_insert_with(|| Arc::new(saved().unwrap_or_else(|| self.visit(&Folders::default(), false)))).clone()
    }
    /// As they are now.
    fn visit(&self, known: &Folders, all: bool) -> Folders {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis() as i64);
        let Ok((found, whole)) = known.look(&self.java, all, now) else {
            self.whole.store(false, Ordering::Relaxed);
            return known.clone();
        };
        self.whole.store(whole, Ordering::Relaxed);
        if found != *known {
            // Through a temporary file: the app may be killed at any moment.
            let tmp = self.saved.with_extension("tmp");
            let _ = std::fs::write(&tmp, serde_json::to_vec(&found).unwrap()).and_then(|()| std::fs::rename(&tmp, &self.saved));
        }
        found
    }

    /// All files as they were the last time.
    pub fn known(&self) -> Vec<(String, u64)> {
        self.folders().list()
    }
    /// The files as they are now. With `all` folders that seem to be the same are looked into too.
    pub fn look(&self, all: bool) -> Vec<(String, u64)> {
        let found = Arc::new(self.visit(&self.folders(), all));
        *self.seen() = Some(found.clone());
        found.list()
    }
    /// See `Vfs` in the core.
    pub fn whole(&self) -> bool {
        self.whole.load(Ordering::Relaxed)
    }
    /// See `Vfs` in the core.
    pub fn find(&self, path: &str) -> Option<Option<(String, u64)>> {
        Some(self.folders().find(path).map(|f| (f.path, f.size)))
    }

    fn uri(&self, path: &str) -> io::Result<String> {
        // Of this very file: it may be the one to delete.
        self.folders().find(path).filter(|f| f.path == path).map(|f| f.uri).ok_or(io::ErrorKind::NotFound.into())
    }

    pub fn open(&self, path: &str) -> io::Result<File> {
        let uri = self.uri(path)?;
        let fd = self.java.call(|env, class| {
            let uri = env.new_string(uri)?;
            env.call_static_method(class, "open", "(Ljava/lang/String;)I", &[JValue::from(&uri)])?.i()
        });
        // Java has let go of the descriptor, so it is ours to close.
        Ok(unsafe { File::from_raw_fd(fd.map_err(io::Error::other)?) })
    }

    /// When a file was changed the last time, in milliseconds, if the system knows.
    pub fn changed(&self, path: &str) -> Option<i64> {
        self.java.changed(&self.uri(path).ok()?).ok().filter(|t| *t > 0)
    }

    /// Where a file is on the phone, as file managers show it. None when it is not there, but, say, in a cloud.
    pub fn place(&self, path: &str) -> Option<String> {
        if !path.ends_with('/') {
            return real_path(&self.uri(path).ok()?);
        }
        // A folder is where its files are.
        let (file, _) = self.known().into_iter().find(|f| f.0.starts_with(path))?;
        Some(real_path(&self.uri(&file).ok()?)?.strip_suffix(&file[path.len()..])?.into())
    }

    pub fn delete(&self, path: &str) -> Result<(), String> {
        let uri = self.uri(path).map_err(|_| "the file is gone")?;
        self.java.ask("delete", &uri)?.map_or(Ok(()), Err)
    }
}

/// The class HostPlugin. Tauri looks through all of its methods on the main thread, while at the
/// start the page waits for that thread. Nobody wants the plugin before the page has drawn itself,
/// so whoever comes first makes it.
struct Plugin<R: Runtime> {
    api: PluginApi<R, ()>,
    made: Mutex<Option<PluginHandle<R>>>,
}
impl<R: Runtime> Plugin<R> {
    fn get(&self) -> Result<PluginHandle<R>, String> {
        let mut made = self.made.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(made) = &*made {
            return Ok(made.clone());
        }
        let new = self.api.register_android_plugin("dict.host", "HostPlugin").map_err(|e| e.to_string())?;
        Ok(made.insert(new).clone())
    }
}

pub struct Host<R: Runtime> {
    plugin: Arc<Plugin<R>>,
    files: Arc<Files>,
}
impl<R: Runtime> Clone for Host<R> {
    fn clone(&self) -> Self {
        Host { plugin: self.plugin.clone(), files: self.files.clone() }
    }
}

pub fn start<R: Runtime>(_: &AppHandle<R>, api: PluginApi<R, ()>) -> Result<Host<R>, Box<dyn std::error::Error>> {
    Ok(Host { plugin: Arc::new(Plugin { api, made: Mutex::default() }), files: FILES.wait().clone() })
}

#[derive(Deserialize)]
struct Picked {
    picked: bool,
}
#[derive(Deserialize)]
struct Text {
    text: String,
}

impl<R: Runtime> Host<R> {
    fn run<T: DeserializeOwned>(&self, command: &str, args: Value) -> Result<T, String> {
        self.plugin.get()?.run_mobile_plugin(command, args).map_err(|e| e.to_string())
    }

    /// For what concerns the window the user is looking at.
    fn run_in<T: DeserializeOwned>(&self, w: &WebviewWindow<R>, command: &str, args: Value) -> Result<T, String> {
        self.plugin.get()?.run_mobile_plugin_with_webview(w.as_ref(), command, args).map_err(|e| e.to_string())
    }

    pub fn files(&self) -> Arc<Files> {
        self.files.clone()
    }

    /// Has the main thread call `answer` of the class Native as soon as it is free.
    pub fn answer(&self) -> Result<(), String> {
        self.files.java.ask("answer", "").map(drop)
    }

    /// What the page of a new window is told about it, see `Start` in backend.ts. Given out once.
    pub fn start(&self, window: &str) -> Option<Value> {
        serde_json::from_str(&self.files.java.ask("start", window).ok()??).ok()
    }

    /// The page has drawn itself, and whatever stood in its place may go.
    pub fn shown(&self, w: &WebviewWindow<R>) -> Result<(), String> {
        self.files.java.ask("shown", w.label()).map(drop)
    }

    pub fn add_folder(&self, w: &WebviewWindow<R>) -> Result<bool, String> {
        Ok(self.run_in::<Picked>(w, "pickFolder", json!({}))?.picked)
    }

    /// `[{ id, name }]`
    pub fn folders(&self) -> Result<Value, String> {
        self.run::<Value>("folders", json!({})).map(|mut v| v["folders"].take())
    }

    pub fn forget_folder(&self, id: &str) -> Result<(), String> {
        self.run::<Value>("forgetFolder", json!({ "uri": id })).map(drop)
    }

    pub fn speak(&self, text: &str, lang: &str) -> Result<(), String> {
        self.run::<Value>("speak", json!({ "text": text, "lang": lang })).map(drop)
    }

    pub fn open_url(&self, w: &WebviewWindow<R>, url: &str) -> Result<(), String> {
        self.run_in::<Value>(w, "openUrl", json!({ "url": url })).map(drop)
    }

    /// Shows the folder of a dictionary in the file manager. False when no app can do that.
    pub fn open_folder(&self, w: &WebviewWindow<R>, path: &str) -> Result<bool, String> {
        let place = self.files.place(path).ok_or("not a file of this device")?;
        let folder = &place[..place.rfind('/').ok_or("no folder")?];
        let id = folder_id(folder).ok_or("not a folder of this device")?;
        Ok(self.run_in::<Picked>(w, "openFolder", json!({ "id": id }))?.picked)
    }

    /// A picture from a site, in base64.
    pub fn picture(&self, url: &str) -> Result<String, String> {
        Ok(self.run::<Text>("picture", json!({ "url": url }))?.text)
    }

    /// A step on the way to a new version of the app, see Update.kt: `look`, `load`, `part` or `install`.
    pub fn update(&self, w: &WebviewWindow<R>, step: &str) -> Result<Value, String> {
        self.run_in(w, "update", json!({ "step": step }))
    }

    pub fn paste(&self, w: &WebviewWindow<R>) -> Result<String, String> {
        Ok(self.run_in::<Text>(w, "paste", json!({}))?.text)
    }

    pub fn copy(&self, w: &WebviewWindow<R>, text: &str) -> Result<(), String> {
        self.run_in::<Value>(w, "copy", json!({ "word": text })).map(drop)
    }

    /// Hands a text to another app. False when the system has no way to do that.
    pub fn share(&self, w: &WebviewWindow<R>, title: &str, text: &str) -> Result<bool, String> {
        Ok(self.run_in::<Picked>(w, "share", json!({ "name": title, "text": text }))?.picked)
    }

    /// `{ code: name }` in the language `lang`.
    pub fn language_names(&self, codes: &[String], lang: &str) -> Result<Value, String> {
        self.run("languageNames", json!({ "codes": codes, "lang": lang }))
    }

    pub fn save(&self, w: &WebviewWindow<R>, name: &str, text: &str) -> Result<bool, String> {
        Ok(self.run_in::<Picked>(w, "save", json!({ "name": name, "text": text }))?.picked)
    }

    /// `{ query?, popup, side? }`
    pub fn take_query(&self, w: &WebviewWindow<R>) -> Result<Value, String> {
        self.run_in(w, "takeQuery", json!({}))
    }

    pub fn theme(&self, w: &WebviewWindow<R>, dark: bool, color: &str) -> Result<(), String> {
        self.run_in::<Value>(w, "theme", json!({ "dark": dark, "color": color })).map(drop)
    }

    /// The file of a font of the system, by weight and script, and its type.
    pub fn system_font(&self, key: &str) -> Option<(String, String)> {
        let found = self.files.java.ask("font", key).ok()??;
        found.split_once('\0').map(|(path, mime)| (path.into(), mime.into()))
    }

    /// Whether words from other apps open on the whole screen.
    pub fn popup_full(&self, full: bool) -> Result<(), String> {
        self.run::<Value>("popupFull", json!({ "full": full })).map(drop)
    }

    /// Moves the popup to the top or to the bottom of the screen.
    pub fn dock(&self, w: &WebviewWindow<R>, top: bool, smooth: bool) -> Result<(), String> {
        self.run_in::<Value>(w, "dock", json!({ "top": top, "smooth": smooth })).map(drop)
    }

    /// Brings the keyboard for the field that has the focus in the page.
    pub fn keyboard(&self, w: &WebviewWindow<R>) -> Result<(), String> {
        self.run_in::<Value>(w, "keyboard", json!({})).map(drop)
    }

    /// What is being read in the app and in which tab, for a page that has to begin anew. Empty on other screens.
    pub fn reading(&self, w: &WebviewWindow<R>, word: &str, tab: u32) -> Result<(), String> {
        self.run_in::<Value>(w, "reading", json!({ "word": word, "tab": tab })).map(drop)
    }

    /// Whether a field at the bottom goes up together with the keyboard.
    pub fn follow(&self, on: bool) -> Result<(), String> {
        self.run::<Value>("follow", json!({ "on": on })).map(drop)
    }

    /// Whether the volume keys turn pages.
    pub fn volume_keys(&self, on: bool) -> Result<(), String> {
        self.run::<Value>("volumeKeys", json!({ "full": on })).map(drop)
    }

    /// A short vibration, from 1 to 100.
    pub fn tick(&self, power: u8) -> Result<(), String> {
        self.run::<Value>("tick", json!({ "power": power })).map(drop)
    }

    /// What the app is busy with, or null. Answers whether that may go on out of sight.
    pub fn busy(&self, w: &WebviewWindow<R>, work: Value) -> Result<bool, String> {
        Ok(self.run_in::<Picked>(w, "busy", json!({ "work": work }))?.picked)
    }

    pub fn ask_to_tell(&self, w: &WebviewWindow<R>) -> Result<(), String> {
        self.run_in::<Value>(w, "askToTell", json!({})).map(drop)
    }

    /// Leaves the popup for the app itself.
    pub fn open_main(&self, w: &WebviewWindow<R>, word: &str) -> Result<(), String> {
        self.run_in::<Value>(w, "openMain", json!({ "word": word })).map(drop)
    }

    /// Offers an icon for the home screen that opens the app in this group of dictionaries. False when there can be none.
    pub fn pin(&self, w: &WebviewWindow<R>, group: &str, name: &str, letters: &str) -> Result<bool, String> {
        Ok(self.run_in::<Picked>(w, "pin", json!({ "group": group, "name": name, "letters": letters }))?.picked)
    }

    /// `names` has `[name, letters]` for the id of each group, `gone` is for icons whose group is not among them.
    pub fn keep_pins(&self, names: Value, gone: &str) -> Result<(), String> {
        self.run::<Value>("keepPins", json!({ "names": names, "gone": gone })).map(drop)
    }

    pub fn close(&self, w: &WebviewWindow<R>) -> Result<(), String> {
        self.run_in::<Value>(w, "close", json!({})).map(drop)
    }
}
