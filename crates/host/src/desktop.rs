use serde::de::DeserializeOwned;
use std::{fs::File, io, marker::PhantomData, path::{Path, PathBuf}, sync::{atomic::{AtomicBool, Ordering}, Arc, RwLock}};
use tauri::{plugin::PluginApi, AppHandle, Manager, Runtime, WebviewWindow};

/// The files of the user.
pub struct Files {
    folders: RwLock<Vec<PathBuf>>,
    whole: AtomicBool,
}
impl Files {
    pub fn known(&self) -> Vec<(String, u64)> {
        self.look(true)
    }
    pub fn look(&self, _all: bool) -> Vec<(String, u64)> {
        let mut out = Vec::new();
        let folders = self.folders.read().unwrap();
        let mut whole = !folders.is_empty();
        for f in folders.iter() {
            let before = out.len();
            // Where a disk was mounted there may be an empty folder.
            whole &= walk(f, &mut out) && out.len() > before;
        }
        self.whole.store(whole, Ordering::Relaxed);
        out
    }
    /// See `Vfs` in the core.
    pub fn whole(&self) -> bool {
        self.whole.load(Ordering::Relaxed)
    }

    pub fn find(&self, _path: &str) -> Option<Option<(String, u64)>> {
        None
    }

    pub fn open(&self, path: &str) -> io::Result<File> {
        File::open(path)
    }

    /// When a file was changed the last time, in milliseconds.
    pub fn changed(&self, path: &str) -> Option<i64> {
        let time = std::fs::metadata(path).ok()?.modified().ok()?;
        Some(time.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64)
    }

    pub fn place(&self, path: &str) -> Option<String> {
        Some(path.into())
    }

    pub fn delete(&self, path: &str) -> Result<(), String> {
        std::fs::remove_file(path).map_err(|e| e.to_string())
    }
}

/// False when something could not be read.
fn walk(dir: &Path, out: &mut Vec<(String, u64)>) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else { return false };
    let mut whole = true;
    for e in entries {
        let Ok((e, kind)) = e.and_then(|e| e.file_type().map(|kind| (e, kind))) else {
            whole = false;
            continue;
        };
        if kind.is_dir() {
            whole &= walk(&e.path(), out);
        } else if let Ok(m) = e.metadata() {
            out.push((e.path().to_string_lossy().replace('\\', "/"), m.len()));
        } else {
            whole = false;
        }
    }
    whole
}

pub struct Host<R: Runtime> {
    /// The list of chosen folders, one per line.
    config: PathBuf,
    files: Arc<Files>,
    _r: PhantomData<fn() -> R>,
}
impl<R: Runtime> Clone for Host<R> {
    fn clone(&self) -> Self {
        Host { config: self.config.clone(), files: self.files.clone(), _r: PhantomData }
    }
}

pub fn start<R: Runtime, C: DeserializeOwned>(app: &AppHandle<R>, _: PluginApi<R, C>) -> Result<Host<R>, Box<dyn std::error::Error>> {
    let dir = app.path().app_config_dir()?;
    std::fs::create_dir_all(&dir)?;
    let config = dir.join("folders.txt");
    let folders = std::fs::read_to_string(&config).unwrap_or_default().lines().map(PathBuf::from).collect();
    Ok(Host { config, files: Arc::new(Files { folders: RwLock::new(folders), whole: AtomicBool::new(false) }), _r: PhantomData })
}

impl<R: Runtime> Host<R> {
    pub fn files(&self) -> Arc<Files> {
        self.files.clone()
    }

    /// What the page of a new window is told about it, see `Start` in backend.ts.
    pub fn start(&self, _window: &str) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "popup": false }))
    }

    pub fn shown(&self, _: &WebviewWindow<R>) -> Result<(), String> {
        Ok(())
    }

    pub fn add_folder(&self, _: &WebviewWindow<R>) -> Result<bool, String> {
        let Some(dir) = rfd::FileDialog::new().pick_folder() else { return Ok(false) };
        let mut folders = self.files.folders.write().unwrap();
        if !folders.contains(&dir) {
            folders.push(dir);
        }
        self.keep(&folders)?;
        Ok(true)
    }

    fn keep(&self, folders: &[PathBuf]) -> Result<(), String> {
        let text: Vec<_> = folders.iter().map(|f| f.to_string_lossy()).collect();
        std::fs::write(&self.config, text.join("\n")).map_err(|e| e.to_string())
    }

    /// `[{ id, name }]`
    pub fn folders(&self) -> Result<serde_json::Value, String> {
        let folders = self.files.folders.read().unwrap();
        Ok(folders.iter().map(|f| serde_json::json!({ "id": f, "name": f })).collect())
    }

    pub fn forget_folder(&self, id: &str) -> Result<(), String> {
        let mut folders = self.files.folders.write().unwrap();
        folders.retain(|f| f != Path::new(id));
        self.keep(&folders)
    }

    pub fn speak(&self, _text: &str, _lang: &str) -> Result<(), String> {
        Err("no speech on this platform yet".into())
    }

    pub fn open_url(&self, _: &WebviewWindow<R>, url: &str) -> Result<(), String> {
        let (program, args): (&str, &[&str]) = if cfg!(target_os = "macos") {
            ("open", &[])
        } else if cfg!(windows) {
            ("rundll32", &["url.dll,FileProtocolHandler"])
        } else {
            ("xdg-open", &[])
        };
        std::process::Command::new(program).args(args).arg(url).spawn().map(drop).map_err(|e| e.to_string())
    }

    /// Shows the folder of a dictionary in the file manager.
    pub fn open_folder(&self, w: &WebviewWindow<R>, path: &str) -> Result<bool, String> {
        let folder = Path::new(path).parent().filter(|_| !path.ends_with('/')).unwrap_or(Path::new(path));
        if cfg!(windows) {
            let folder = folder.to_string_lossy().replace('/', "\\");
            return std::process::Command::new("explorer").arg(folder).spawn().map(|_| true).map_err(|e| e.to_string());
        }
        self.open_url(w, &folder.to_string_lossy()).map(|()| true)
    }

    /// Only on Android: elsewhere the interface can load pictures by itself.
    pub fn picture(&self, _: &str) -> Result<String, String> {
        Err("not on this system".into())
    }

    /// Only on Android.
    pub fn update(&self, _: &WebviewWindow<R>, _: &str) -> Result<serde_json::Value, String> {
        Err("not on this system".into())
    }

    pub fn paste(&self, _: &WebviewWindow<R>) -> Result<String, String> {
        arboard::Clipboard::new().and_then(|mut c| c.get_text()).map_err(|e| e.to_string())
    }

    pub fn copy(&self, _: &WebviewWindow<R>, text: &str) -> Result<(), String> {
        arboard::Clipboard::new().and_then(|mut c| c.set_text(text)).map_err(|e| e.to_string())
    }

    pub fn share(&self, _: &WebviewWindow<R>, _title: &str, _text: &str) -> Result<bool, String> {
        Ok(false)
    }

    /// The browser engines of desktops know the names themselves.
    pub fn language_names(&self, _codes: &[String], _lang: &str) -> Result<serde_json::Value, String> {
        Ok(serde_json::json!({}))
    }

    pub fn save(&self, _: &WebviewWindow<R>, name: &str, text: &str) -> Result<bool, String> {
        let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() else { return Ok(false) };
        std::fs::write(path, text).map(|_| true).map_err(|e| e.to_string())
    }

    pub fn take_query(&self, _: &WebviewWindow<R>) -> Result<serde_json::Value, String> {
        Ok(serde_json::json!({ "popup": false }))
    }

    pub fn popup_full(&self, _full: bool) -> Result<(), String> {
        Ok(())
    }

    pub fn dock(&self, _: &WebviewWindow<R>, _top: bool, _smooth: bool) -> Result<(), String> {
        Ok(())
    }

    pub fn keyboard(&self, _: &WebviewWindow<R>) -> Result<(), String> {
        Ok(())
    }

    pub fn reading(&self, _: &WebviewWindow<R>, _word: &str, _tab: u32) -> Result<(), String> {
        Ok(())
    }

    pub fn follow(&self, _on: bool) -> Result<(), String> {
        Ok(())
    }

    pub fn tick(&self, _power: u8) -> Result<(), String> {
        Ok(())
    }

    pub fn volume_keys(&self, _on: bool) -> Result<(), String> {
        Ok(())
    }

    /// Nobody stops an app here because it is not seen.
    pub fn busy(&self, _: &WebviewWindow<R>, _work: serde_json::Value) -> Result<bool, String> {
        Ok(true)
    }

    pub fn ask_to_tell(&self, _: &WebviewWindow<R>) -> Result<(), String> {
        Ok(())
    }

    pub fn open_main(&self, _: &WebviewWindow<R>, _word: &str) -> Result<(), String> {
        Ok(())
    }

    pub fn pin(&self, _: &WebviewWindow<R>, _group: &str, _name: &str, _letters: &str) -> Result<bool, String> {
        Ok(false)
    }

    pub fn keep_pins(&self, _names: serde_json::Value, _gone: &str) -> Result<(), String> {
        Ok(())
    }

    pub fn close(&self, w: &WebviewWindow<R>) -> Result<(), String> {
        w.close().map_err(|e| e.to_string())
    }

    pub fn theme(&self, _: &WebviewWindow<R>, _dark: bool, _color: &str) -> Result<(), String> {
        Ok(())
    }

    pub fn system_font(&self, _key: &str) -> Option<(String, String)> {
        None
    }
}
