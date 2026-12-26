package io.github.teith.notadict

import android.app.Application
import android.content.Context
import dict.host.begin
import dict.host.beginBrowser
import dict.host.trim

class App : Application() {
  override fun attachBaseContext(base: Context) {
    super.attachBaseContext(base)
    begin(this, LIBRARY)
  }

  override fun onCreate() {
    super.onCreate()
    beginBrowser(this)
  }

  override fun onTrimMemory(level: Int) {
    super.onTrimMemory(level)
    trim(this, level)
  }

  companion object {
    /** Rust, see src-tauri/Cargo.toml. */
    const val LIBRARY = "dict_app"
  }
}
