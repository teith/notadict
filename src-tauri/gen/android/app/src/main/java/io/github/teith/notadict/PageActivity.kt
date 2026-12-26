package io.github.teith.notadict

import android.content.res.Configuration
import android.os.Bundle
import android.view.KeyEvent
import android.view.View
import android.webkit.WebView
import androidx.annotation.Keep
import app.tauri.plugin.PluginManager
import dict.host.Room
import dict.host.arrived
import dict.host.changed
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
  private val room by lazy { Room(this) }

  /** Called by Tauri. */
  @Keep
  fun getPluginManager(): PluginManager = PluginManager

  override fun onCreate(savedInstanceState: Bundle?) {
    super.onCreate(savedInstanceState)
    super.setContentView(room)
  }

  override fun onWebViewCreate(webView: WebView) = prepare(this, webView, (webView as RustWebView).id)

  /** Called by wry when the page is ready for its address. */
  override fun setContentView(view: View?) = room.take(view!!)

  override fun onWebViewHistoryChanged(webView: WebView) = arrived(this)

  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    changed(this)
  }

  override fun dispatchKeyEvent(event: KeyEvent) = turnPage(this, event) || super.dispatchKeyEvent(event)
}
