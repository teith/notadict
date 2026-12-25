//! Folders come from the system picker, so the app needs no storage permission.

use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use std::{collections::HashMap, fs::File, io, os::fd::FromRawFd, sync::{Arc, RwLock}};
use tauri::{plugin::{PluginApi, PluginHandle}, AppHandle, Runtime, WebviewWindow};

pub struct Host<R: Runtime> {
    plugin: PluginHandle<R>,
    uris: Arc<RwLock<HashMap<String, String>>>,
}
impl<R: Runtime> Clone for Host<R> {
    fn clone(&self) -> Self {
        Host { plugin: self.plugin.clone(), uris: self.uris.clone() }
    }
}

pub fn start<R: Runtime, C: DeserializeOwned>(_: &AppHandle<R>, api: PluginApi<R, C>) -> Result<Host<R>, Box<dyn std::error::Error>> {
    Ok(Host { plugin: api.register_android_plugin("dict.host", "HostPlugin")?, uris: Default::default() })
}

#[derive(Deserialize)]
struct Listing {
    files: Vec<Item>,
}
#[derive(Deserialize)]
struct Item {
    path: String,
    uri: String,
    size: u64,
}
#[derive(Deserialize)]
struct Fd {
    fd: i32,
}
#[derive(Deserialize)]
struct Picked {
    picked: bool,
}
#[derive(Deserialize)]
struct Text {
    text: String,
}
#[derive(Deserialize)]
struct FontFile {
    found: bool,
    path: Option<String>,
    mime: Option<String>,
}

impl<R: Runtime> Host<R> {
    fn run<T: DeserializeOwned>(&self, command: &str, args: Value) -> Result<T, String> {
        self.plugin.run_mobile_plugin(command, args).map_err(|e| e.to_string())
    }

    /// For what concerns the window the user is looking at.
    fn run_in<T: DeserializeOwned>(&self, w: &WebviewWindow<R>, command: &str, args: Value) -> Result<T, String> {
        self.plugin.run_mobile_plugin_with_webview(w.as_ref(), command, args).map_err(|e| e.to_string())
    }

    pub fn list(&self, quick: bool) -> Result<Vec<(String, u64)>, String> {
        let l: Listing = self.run("list", json!({ "quick": quick }))?;
        let out = l.files.iter().map(|f| (f.path.clone(), f.size)).collect();
        *self.uris.write().unwrap() = l.files.into_iter().map(|f| (f.path, f.uri)).collect();
        Ok(out)
    }

    pub fn open(&self, path: &str) -> io::Result<File> {
        let uri = self.uris.read().unwrap().get(path).cloned().ok_or(io::ErrorKind::NotFound)?;
        let fd: Fd = self.run("open", json!({ "uri": uri })).map_err(io::Error::other)?;
        // The plugin detached the descriptor, so it is ours to close.
        Ok(unsafe { File::from_raw_fd(fd.fd) })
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

    pub fn delete(&self, path: &str) -> Result<(), String> {
        let uri = self.uris.read().unwrap().get(path).cloned().ok_or("the file is gone")?;
        self.run::<Value>("delete", json!({ "uri": uri })).map(drop)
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

    /// Resolves the Android system font file path & mime for the requested weight/script key.
    pub fn system_font(&self, key: &str) -> Result<Option<(String, String)>, String> {
        let f: FontFile = self.run("systemFont", json!({ "key": key }))?;
        Ok(if f.found { Some((f.path.unwrap_or_default(), f.mime.unwrap_or_else(|| "font/ttf".into()))) } else { None })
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
