package io.github.teith.notadict

import android.content.Intent
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.view.KeyEvent
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import dict.host.begin
import dict.host.cover
import dict.host.expect
import dict.host.prepare
import dict.host.takeBack
import dict.host.turnPage

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    begin(this, App.LIBRARY)
    expect(this)
    // The bars of the system too: light ones over a dark page would still blink.
    // Before Android 8 the buttons are always white and need a shade, the usual one of
    // enableEdgeToEdge: over a dark page too, for the theme may change while the app is open.
    val shade = Color.argb(0x80, 0x1b, 0x1b, 0x1b)
    val bars = if (cover(this) { id }) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, shade)
    enableEdgeToEdge(bars, if (Build.VERSION.SDK_INT < 26) SystemBarStyle.dark(shade) else bars)
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) = prepare(this, webView, (webView as RustWebView).id)

  override fun dispatchKeyEvent(event: KeyEvent) = turnPage(this, event) || super.dispatchKeyEvent(event)

  override fun onWebViewHistoryChanged(webView: WebView) {
    super.onWebViewHistoryChanged(webView)
    takeBack(this, webView)
  }

  override fun onNewIntent(intent: Intent) {
    setIntent(intent)
    super.onNewIntent(intent)
    expect(this)
  }
}
