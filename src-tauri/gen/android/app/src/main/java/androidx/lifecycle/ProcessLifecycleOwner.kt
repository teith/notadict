package androidx.lifecycle

/**
 * In place of the library with this name, see build.gradle.kts. Tauri asks it for one thing, to be called once when
 * the first window is made, and for that it was started before the app itself, together with a library that starts others.
 */
object ProcessLifecycleOwner : LifecycleOwner {
  override val lifecycle = LifecycleRegistry(this).apply { currentState = Lifecycle.State.CREATED }

  fun get(): LifecycleOwner = this
}
