//! The start on Android. Java begins it before there is a window, see Start.kt in dict-host:
//! the dictionaries are ready by the time the page wants them.

use super::*;
use jni::{
    objects::{JClass, JString},
    sys::{jboolean, jint, jstring},
    JNIEnv,
};
use std::{
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{Condvar, Mutex, OnceLock},
};

pub static ENGINE: OnceLock<Arc<Engine>> = OnceLock::new();

/// Activities with this number need no page, they have got that of a closed one, see Spare.kt.
pub const GUEST: jint = jint::MAX;

/// Windows that have drawn their first frame, and whether it was the first window of the process.
static DRAWN: (Mutex<Vec<(jint, bool)>>, Condvar) = (Mutex::new(Vec::new()), Condvar::new());

/// Making a page takes the main thread for so long that the first frame of the window has to
/// come before it. Without an id it is the first window, whose id comes back. A window behind
/// the lock screen draws nothing, so the wait has an end.
pub fn drawn(id: Option<jint>) -> Option<jint> {
    let is = |w: &(jint, bool)| id.map_or(w.1, |id| id == w.0);
    let windows = DRAWN.0.lock().unwrap();
    let (mut windows, _) = DRAWN.1.wait_timeout_while(windows, Duration::from_millis(1500), |w| !w.iter().any(is)).unwrap();
    windows.iter().position(is).map(|i| windows.swap_remove(i).0)
}

/// The threads of commands. Tauri would make one for every core at once, and those for slow work
/// would leave after ten seconds, but whoever makes a thread for a popup waits, see Start.kt.
pub fn threads() {
    let threads = tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_keep_alive(Duration::from_secs(24 * 60 * 60)).enable_all().build();
    if let Ok(threads) = threads {
        tauri::async_runtime::set(threads.handle().clone());
        std::mem::forget(threads);
    }
}

/// A panic must not go on into Java.
pub fn guard(f: impl FnOnce()) {
    let _ = catch_unwind(AssertUnwindSafe(f));
}

fn text(env: &mut JNIEnv, s: &JString) -> String {
    env.get_string(s).map(Into::into).unwrap_or_default()
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_begin(mut env: JNIEnv, _: JClass, direct: JClass, data: JString, cache: JString) {
    guard(|| {
        let (data, cache) = (text(&mut env, &data), text(&mut env, &cache));
        let files = Files::begin(&env, &direct, cache.into()).expect("no access to files");
        let engine = ENGINE.get_or_init(|| new_engine(files, PathBuf::from(data).join("index")));
        // Everyone asks for the dictionaries first.
        engine.first(None, ORIGIN);
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_expect(mut env: JNIEnv, _: JClass, word: JString) {
    guard(|| {
        let word = text(&mut env, &word);
        ENGINE.wait().expect(&word, ORIGIN);
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_missing(mut env: JNIEnv, _: JClass, word: JString) -> jboolean {
    let mut missing = false;
    guard(|| {
        let word = text(&mut env, &word);
        missing = ENGINE.get().is_some_and(|e| e.missing(&word));
    });
    missing.into()
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_first(mut env: JNIEnv, _: JClass, start: JString) -> jstring {
    let mut answer = std::ptr::null_mut();
    guard(|| {
        let start = serde_json::from_str(&text(&mut env, &start)).unwrap_or(json!({}));
        let first = first(ENGINE.wait().clone(), start);
        answer = env.new_string(first).map_or(answer, |s| s.into_raw());
    });
    answer
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_warm(_: JNIEnv, _: JClass) {
    guard(|| ENGINE.wait().wake());
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_drawn(_: JNIEnv, _: JClass, window: jint, first: jboolean) {
    guard(|| {
        DRAWN.0.lock().unwrap().push((window, first != 0));
        DRAWN.1.notify_all();
    });
}
