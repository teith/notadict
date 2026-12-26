package io.github.teith.notadict

import android.view.KeyEvent
import android.webkit.WebView
import androidx.annotation.Keep
import app.tauri.plugin.PluginManager
import dict.host.prepare
import dict.host.turnPage

/**
 * A window with the interface, instead of TauriActivity. That one makes the manager of plugins and
 * with it a library for JSON before the first frame, which takes a slow phone up to a tenth of a
 * second. All it does with them there is to tell plugins about the life of the window, and to let
 * them ask other apps through it. Ours wants to hear nothing and asks by itself.
 */
abstract class PageActivity : WryActivity() {
  override val handleBackNavigation = false

  /** Called by Tauri. */
  @Keep
  fun getPluginManager(): PluginManager = PluginManager

  override fun onWebViewCreate(webView: WebView) = prepare(this, webView, (webView as RustWebView).id)

  override fun dispatchKeyEvent(event: KeyEvent) = turnPage(this, event) || super.dispatchKeyEvent(event)
}
