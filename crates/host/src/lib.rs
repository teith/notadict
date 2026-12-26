use tauri::{plugin::TauriPlugin, Manager, Runtime};

#[cfg(target_os = "android")]
#[path = "android.rs"]
mod imp;
#[cfg(not(target_os = "android"))]
#[path = "desktop.rs"]
mod imp;

#[cfg(any(target_os = "android", test))]
mod folders;

pub use imp::{Files, Host};

pub trait HostExt<R: Runtime> {
    fn host(&self) -> tauri::State<'_, Host<R>>;
}
impl<R: Runtime, T: Manager<R>> HostExt<R> for T {
    fn host(&self) -> tauri::State<'_, Host<R>> {
        self.state()
    }
}

pub fn init<R: Runtime>() -> TauriPlugin<R> {
    tauri::plugin::Builder::new("host")
        .setup(|app, api| {
            app.manage(imp::start(app, api)?);
            Ok(())
        })
        .build()
}
