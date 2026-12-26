package androidx.appcompat.app

import android.os.Looper
import androidx.activity.ComponentActivity
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleObserver

/**
 * In place of the library with this name, on which Tauri is built, see build.gradle.kts. The library gives the look
 * of new Androids to widgets on old ones. All that is seen here is a page, and before the first frame a slow phone
 * spent up to a tenth of a second on themes and layouts for widgets that never came.
 */
open class AppCompatActivity : ComponentActivity() {
  /**
   * A plugin of Tauri wants to be told of the back button, which is ours, see takeBack in Windows.kt. Only the main
   * thread may ask for that, and it does not make the plugin, see Deputy in src-tauri/src/android.rs. A window that
   * is gone needs no buttons, so that is what it is for other threads.
   */
  override val lifecycle: Lifecycle get() = if (Looper.myLooper() == Looper.getMainLooper()) super.lifecycle else Gone
}

private object Gone : Lifecycle() {
  override val currentState get() = State.DESTROYED
  override fun addObserver(observer: LifecycleObserver) {}
  override fun removeObserver(observer: LifecycleObserver) {}
}
