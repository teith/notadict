package io.github.teith.notadict

import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.view.KeyEvent
import android.webkit.WebView
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import dict.host.cover
import dict.host.prepare
import dict.host.takeBack
import dict.host.turnPage

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // The bars of the system too: light ones over a dark page would still blink.
    val bars = if (cover(this)) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, Color.BLACK)
    enableEdgeToEdge(bars, bars)
    super.onCreate(savedInstanceState)
  }

  override fun onWebViewCreate(webView: WebView) = prepare(this, webView)

  override fun dispatchKeyEvent(event: KeyEvent) = turnPage(this, event) || super.dispatchKeyEvent(event)

  override fun onWebViewHistoryChanged(webView: WebView) {
    super.onWebViewHistoryChanged(webView)
    takeBack(this, webView)
  }

  override fun onNewIntent(intent: Intent) {
    setIntent(intent)
    super.onNewIntent(intent)
  }
}
