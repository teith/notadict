//! Folders come from the system picker, so the app needs no storage permission.

use jni::{
    objects::{GlobalRef, JClass, JString, JValue},
    JNIEnv, JavaVM,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs::File,
    io,
    os::fd::FromRawFd,
    path::PathBuf,
    sync::{Arc, OnceLock, RwLock},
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

#[derive(Serialize, Deserialize)]
struct Listing {
    files: Vec<Item>,
}
#[derive(Serialize, Deserialize)]
struct Item {
    path: String,
    uri: String,
    size: u64,
}

/// The files of the user. They are there before the window and the plugin.
pub struct Files {
    java: Direct,
    /// The list as it was the last time.
    saved: PathBuf,
    uris: RwLock<HashMap<String, String>>,
}
static FILES: OnceLock<Arc<Files>> = OnceLock::new();

impl Files {
    /// To be called from Java, with the class dict.host.Direct and the folder for caches.
    pub fn begin(env: &JNIEnv, direct: &JClass, cache: PathBuf) -> jni::errors::Result<Arc<Files>> {
        let java = Direct { vm: env.get_java_vm()?, class: env.new_global_ref(direct)? };
        Ok(FILES.get_or_init(|| Arc::new(Files { java, saved: cache.join("files.json"), uris: RwLock::default() })).clone())
    }

    pub fn list(&self, quick: bool) -> Vec<(String, u64)> {
        let saved = || serde_json::from_slice::<Listing>(&std::fs::read(&self.saved).ok()?).ok();
        // Asking the system about every folder is slow, and a start cannot wait.
        let known = if quick { saved() } else { None };
        let Some(listing) = known.or_else(|| self.look()).or_else(saved) else { return Vec::new() };
        let list = listing.files.iter().map(|f| (f.path.clone(), f.size)).collect();
        *self.uris.write().unwrap() = listing.files.into_iter().map(|f| (f.path, f.uri)).collect();
        list
    }
    /// Goes through the folders.
    fn look(&self) -> Option<Listing> {
        let all = self.java.call(|env, class| {
            let all: JString = env.call_static_method(class, "list", "()Ljava/lang/String;", &[])?.l()?.into();
            let all = env.get_string(&all)?.into();
            Ok(all)
        });
        let all: String = all.ok()?;
        let mut parts = all.split('\0').map(str::to_string);
        let mut files = Vec::new();
        while let (Some(path), Some(uri), Some(size)) = (parts.next(), parts.next(), parts.next()) {
            files.push(Item { path, uri, size: size.parse().unwrap_or(0) });
        }
        let listing = Listing { files };
        // Through a temporary file: the app may be killed at any moment.
        let tmp = self.saved.with_extension("tmp");
        let _ = std::fs::write(&tmp, serde_json::to_vec(&listing).ok()?).and_then(|()| std::fs::rename(&tmp, &self.saved));
        Some(listing)
    }

    fn uri(&self, path: &str) -> io::Result<String> {
        let known = || self.uris.read().unwrap().get(path).cloned();
        let uri = known().or_else(|| {
            // Nobody may have asked for the list yet.
            self.list(true);
            known()
        });
        uri.ok_or(io::ErrorKind::NotFound.into())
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

    pub fn delete(&self, path: &str) -> Result<(), String> {
        let uri = self.uri(path).map_err(|_| "the file is gone")?;
        self.java.ask("delete", &uri)?.map_or(Ok(()), Err)
    }
}

pub struct Host<R: Runtime> {
    plugin: PluginHandle<R>,
    files: Arc<Files>,
}
impl<R: Runtime> Clone for Host<R> {
    fn clone(&self) -> Self {
        Host { plugin: self.plugin.clone(), files: self.files.clone() }
    }
}

pub fn start<R: Runtime, C: DeserializeOwned>(_: &AppHandle<R>, api: PluginApi<R, C>) -> Result<Host<R>, Box<dyn std::error::Error>> {
    Ok(Host { plugin: api.register_android_plugin("dict.host", "HostPlugin")?, files: FILES.wait().clone() })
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
        self.plugin.run_mobile_plugin(command, args).map_err(|e| e.to_string())
    }

    /// For what concerns the window the user is looking at.
    fn run_in<T: DeserializeOwned>(&self, w: &WebviewWindow<R>, command: &str, args: Value) -> Result<T, String> {
        self.plugin.run_mobile_plugin_with_webview(w.as_ref(), command, args).map_err(|e| e.to_string())
    }

    pub fn files(&self) -> Arc<Files> {
        self.files.clone()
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

    /// A picture from a site, in base64.
    pub fn picture(&self, url: &str) -> Result<String, String> {
        Ok(self.run::<Text>("picture", json!({ "url": url }))?.text)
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

    /// Whether the volume keys turn pages.
    pub fn volume_keys(&self, on: bool) -> Result<(), String> {
        self.run::<Value>("volumeKeys", json!({ "full": on })).map(drop)
    }

    /// Leaves the popup for the app itself.
    pub fn open_main(&self, w: &WebviewWindow<R>, word: &str) -> Result<(), String> {
        self.run_in::<Value>(w, "openMain", json!({ "word": word })).map(drop)
    }

    pub fn close(&self, w: &WebviewWindow<R>) -> Result<(), String> {
        self.run_in::<Value>(w, "close", json!({})).map(drop)
    }
}
