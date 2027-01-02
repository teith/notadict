//! The start on Android. Java begins it before there is a window, see Start.kt in dict-host:
//! the dictionaries are ready by the time the page wants them.

use super::*;
use jni::{
    objects::{JClass, JString},
    sys::{jboolean, jint, jstring, JNI_VERSION_1_6},
    JNIEnv, JavaVM, NativeMethod,
};
use std::{
    ffi::{c_char, c_int, c_void},
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{Barrier, Condvar, Mutex, OnceLock},
};
use tauri::wry::prelude::{
    dispatch, find_class,
    ndk::looper::{ForeignLooper, ThreadLooper},
};

pub static ENGINE: OnceLock<Arc<Engine>> = OnceLock::new();

/// The system gets back what the program has let go of. Else it counts as taken until the program wants it again, and whoever asks
/// how much memory is free hears that there is little.
pub fn give_back() {
    unsafe extern "C" {
        fn dlsym(of: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    /// All libraries that are there, see dlfcn.h.
    const ANY: *mut c_void = if cfg!(target_pointer_width = "64") { 0 } else { 0xffff_ffff_usize } as *mut c_void;
    /// See malloc.h.
    const M_PURGE: c_int = -101;
    // Android 8 is the first one that has it, and 9 the first one that knows this option, so it cannot be linked.
    let found = unsafe { dlsym(ANY, c"mallopt".as_ptr()) };
    if !found.is_null() {
        let mallopt = unsafe { std::mem::transmute::<*mut c_void, extern "C" fn(c_int, c_int) -> c_int>(found) };
        mallopt(M_PURGE, 0);
    }
}

/// Activities with this number need no page, they have got that of a closed one, see Spare.kt.
pub const GUEST: jint = jint::MAX;

// Written by the attribute over `run`.
unsafe extern "C" {
    /// Begins the thread that makes windows, which goes to `run`.
    fn Java_io_github_teith_notadict_Rust_onFirstActivityCreate(_: JNIEnv, _: JClass);
    /// The thread that calls it answers from then on whatever wry asks the main thread for.
    fn Java_io_github_teith_notadict_Rust_onFirstActivityCreateWry(_: JNIEnv, _: JClass);
    fn Java_io_github_teith_notadict_Rust_onCreate();
    fn Java_io_github_teith_notadict_Rust_onStart();
    fn Java_io_github_teith_notadict_Rust_onResume();
    fn Java_io_github_teith_notadict_Rust_onWindowFocusChanged();
}

/// tao begins that thread in the first activity, and the main thread waits for it there: whoever wants a thread
/// while the system is busy with the start of an app may stand still for tens of milliseconds. So it is
/// done in advance, see Start.kt, and what the activity calls only says that there is one. None when Java
/// did not agree to that.
static ACTIVITY: (Mutex<Option<bool>>, Condvar) = (Mutex::new(None), Condvar::new());

/// The library has been read, and nobody could call anything in it yet. What the main thread calls before the
/// first frame is told to Java here. To find it by its name later, Java would have to wait until another
/// thread has loaded the browser.
#[unsafe(no_mangle)]
extern "system" fn JNI_OnLoad(vm: JavaVM, _: *mut c_void) -> jint {
    guard(|| {
        let mut env = vm.get_env().unwrap();
        let java = env.get_java_vm().unwrap();
        let mut tell = |class: &str, name: &str, sig: &str, function: *const ()| {
            let method = NativeMethod { name: name.into(), sig: sig.into(), fn_ptr: function as *mut c_void };
            let agreed = env.register_native_methods(class, &[method]).is_ok();
            if !agreed {
                let _ = env.exception_clear();
            }
            agreed
        };
        let (rust, window) = ("io/github/teith/notadict/Rust", "(Lio/github/teith/notadict/WryActivity;)V");
        tell(rust, "onCreate", window, Java_io_github_teith_notadict_Rust_onCreate as *const ());
        tell(rust, "onStart", window, Java_io_github_teith_notadict_Rust_onStart as *const ());
        tell(rust, "onResume", window, Java_io_github_teith_notadict_Rust_onResume as *const ());
        tell(rust, "onWindowFocusChanged", &window.replace(')', "Z)"), Java_io_github_teith_notadict_Rust_onWindowFocusChanged as *const ());
        tell("dict/host/Native", "answer", "()V", Java_dict_host_Native_answer as *const ());
        tell("dict/host/Native", "missing", "(Ljava/lang/String;)Z", Java_dict_host_Native_missing as *const ());
        tell("dict/host/Native", "drawn", "(IZ)V", Java_dict_host_Native_drawn as *const ());
        if tell(rust, "onFirstActivityCreateWry", "()V", later as *const ()) {
            let _ = JAVA.set(java);
        }
        *ACTIVITY.0.lock().unwrap() = tell(rust, "onFirstActivityCreate", "()V", activity as *const ()).then_some(false);
    });
    JNI_VERSION_1_6
}

extern "system" fn activity(_: JNIEnv, _: JClass) {
    guard(|| {
        *ACTIVITY.0.lock().unwrap() = Some(true);
        ACTIVITY.1.notify_all();
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_windows(env: JNIEnv, class: JClass) {
    if ACTIVITY.0.lock().unwrap().is_some() {
        unsafe { Java_io_github_teith_notadict_Rust_onFirstActivityCreate(env, class) }
    }
}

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

/// There when the main thread leaves it to a deputy to answer.
static JAVA: OnceLock<JavaVM> = OnceLock::new();

/// Called by the main thread in the first activity, which would answer from then on.
extern "system" fn later(_: JNIEnv, _: JClass) {}

/// Before the first window Tauri has the main thread make two plugins and waits for each. But that thread has
/// a frame to draw and then a browser to start, which takes a slow phone a second, and only after that the
/// window could be prepared. The plugins do not mind who makes them, so meanwhile another thread answers.
pub struct Deputy {
    looper: ForeignLooper,
    over: Arc<AtomicBool>,
    left: mpsc::Receiver<()>,
}
impl Deputy {
    /// Comes back when there is an activity, for the plugins belong to one.
    pub fn new() -> Option<Self> {
        let deputy = JAVA.get().map(|java| {
            let (tx, rx) = mpsc::channel();
            let (leaves, left) = mpsc::channel();
            let over = Arc::new(AtomicBool::new(false));
            let is_over = over.clone();
            std::thread::spawn(move || {
                let env = java.attach_current_thread().unwrap();
                let looper = ThreadLooper::prepare();
                unsafe { Java_io_github_teith_notadict_Rust_onFirstActivityCreateWry(env.unsafe_clone(), JClass::default()) };
                let _ = tx.send(looper.as_foreign().clone());
                while !is_over.load(Ordering::Acquire) {
                    let _ = looper.poll_once();
                }
                let _ = leaves.send(());
            });
            Self { looper: rx.recv().unwrap(), over, left }
        });
        // The process may have been started for something else, and then there will be no window.
        drop(ACTIVITY.1.wait_while(ACTIVITY.0.lock().unwrap(), |there| *there == Some(false)).unwrap());
        // The page will need them, and the main thread would have to read them then.
        dispatch(|env, activity, _| {
            for class in ["RustWebView", "RustWebViewClient", "RustWebChromeClient", "Ipc"] {
                if find_class(env, activity, format!("io/github/teith/notadict/{class}")).is_err() {
                    let _ = env.exception_clear();
                }
            }
        });
        deputy
    }
    /// The main thread answers itself, as soon as it is free.
    pub fn leave(self, host: &Host<Wry>) {
        self.over.store(true, Ordering::Release);
        self.looper.wake();
        // Its thread may take longer to end, for that is like making one, see Start.kt.
        let _ = self.left.recv();
        let _ = host.answer();
    }
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_answer(env: JNIEnv, class: JClass) {
    unsafe { Java_io_github_teith_notadict_Rust_onFirstActivityCreateWry(env, class) }
}

/// The threads of commands. Tauri would make one for every core at once, and those for slow work
/// would leave after ten seconds, but whoever makes a thread for a popup waits, see Start.kt.
pub fn threads() {
    let threads = tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_keep_alive(Duration::from_secs(24 * 60 * 60)).enable_all().build();
    if let Ok(threads) = threads {
        // The first two for slow work: each of these tasks waits for the other one.
        let both = Arc::new(Barrier::new(2));
        for _ in 0..2 {
            let both = both.clone();
            threads.spawn_blocking(move || both.wait());
        }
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
extern "system" fn Java_dict_host_Native_gather(_: JNIEnv, _: JClass) {
    guard(|| ENGINE.wait().gather());
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_expect(mut env: JNIEnv, _: JClass, word: JString) {
    guard(|| {
        let word = text(&mut env, &word);
        ENGINE.wait().expect(&word, ORIGIN);
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_guess(mut env: JNIEnv, _: JClass, letters: JString) {
    guard(|| {
        let letters = text(&mut env, &letters);
        ENGINE.wait().guess(&letters);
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
extern "system" fn Java_dict_host_Native_renew(_: JNIEnv, _: JClass) {
    guard(|| {
        let engine = ENGINE.wait();
        // That is how the page asks for it.
        let _ = engine.call("refresh", &json!({}));
        engine.wake();
        engine.tidy();
    });
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_tidy(_: JNIEnv, _: JClass) {
    guard(|| ENGINE.wait().tidy());
}

#[unsafe(no_mangle)]
extern "system" fn Java_dict_host_Native_drawn(_: JNIEnv, _: JClass, window: jint, first: jboolean) {
    guard(|| {
        DRAWN.0.lock().unwrap().push((window, first != 0));
        DRAWN.1.notify_all();
    });
}
