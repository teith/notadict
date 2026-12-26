//! The core for browsers. Runs in a worker, because file access there is
//! synchronous. The worker supplies a `Host` object, see ui/src/lib/worker.ts.

use dict_core::{Engine, Error, Look, ReadAt, Result, Source, Store, Vfs};
use std::sync::Arc;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    pub type Host;
    /// Dictionary files as JSON: `[[path, size], ...]`.
    #[wasm_bindgen(method)]
    fn list(this: &Host) -> String;
    /// Size of a file, or a negative number when there is none.
    #[wasm_bindgen(method)]
    fn size(this: &Host, own: bool, path: &str) -> f64;
    /// Fills the buffer; false when that fails.
    #[wasm_bindgen(method)]
    fn read(this: &Host, own: bool, path: &str, pos: f64, buf: &mut [u8]) -> bool;
    #[wasm_bindgen(method)]
    fn write(this: &Host, path: &str, data: &[u8]);
    #[wasm_bindgen(method)]
    fn erase(this: &Host, path: &str);
}

struct Shared(Host);
// WebAssembly without threads: nothing is ever shared.
unsafe impl Send for Shared {}
unsafe impl Sync for Shared {}

struct File {
    host: Arc<Shared>,
    own: bool,
    path: String,
    len: u64,
}
impl ReadAt for File {
    fn len(&self) -> u64 {
        self.len
    }
    fn read_at(&self, pos: u64, buf: &mut [u8]) -> std::io::Result<()> {
        if pos + buf.len() as u64 > self.len {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        if self.host.0.read(self.own, &self.path, pos as f64, buf) {
            Ok(())
        } else {
            Err(std::io::Error::other("the browser could not read the file"))
        }
    }
}

struct Files(Arc<Shared>);
impl Files {
    fn file(&self, own: bool, path: &str) -> Option<Source> {
        let len = self.0 .0.size(own, path);
        (len >= 0.0).then(|| Arc::new(File { host: self.0.clone(), own, path: path.into(), len: len as u64 }) as Source)
    }
}
impl Vfs for Files {
    fn list(&self, _: Look) -> Vec<(String, u64)> {
        serde_json::from_str(&self.0 .0.list()).unwrap_or_default()
    }
    fn open(&self, path: &str) -> Result<Source> {
        self.file(false, path).ok_or_else(|| Error::Io(std::io::ErrorKind::NotFound.into()))
    }
}
impl Store for Files {
    fn get(&self, name: &str) -> Option<Source> {
        self.file(true, name)
    }
    fn put(&self, name: &str, data: &[u8]) -> Result<()> {
        self.0 .0.write(name, data);
        Ok(())
    }
    fn remove(&self, name: &str) {
        self.0 .0.erase(name);
    }
}

#[wasm_bindgen]
pub struct Core(Engine);

#[wasm_bindgen]
impl Core {
    #[wasm_bindgen(constructor)]
    pub fn new(host: Host) -> Core {
        let host = Arc::new(Shared(host));
        Core(Engine::new(Arc::new(Files(host.clone())), Arc::new(Files(host))))
    }

    pub fn call(&self, method: &str, args: &str) -> std::result::Result<String, String> {
        let args = serde_json::from_str(args).unwrap_or_default();
        self.0.call(method, &args).map(|v| v.to_string())
    }
}
