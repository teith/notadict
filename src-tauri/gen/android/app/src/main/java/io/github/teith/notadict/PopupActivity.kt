package io.github.teith.notadict

import android.content.res.Configuration
import android.os.Bundle
import android.view.KeyEvent
import android.webkit.WebView
import dict.host.Popup
import dict.host.begin
import dict.host.cover
import dict.host.expect
import dict.host.prepare
import dict.host.release
import dict.host.shape
import dict.host.takeBack
import dict.host.turnPage

/** Words from other apps, in a window over them. */
class PopupActivity : TauriActivity(), Popup {
  override fun onCreate(savedInstanceState: Bundle?) {
    begin(this, App.LIBRARY)
    expect(this)
    cover(this) { id }
    super.onCreate(savedInstanceState)
    shape(this)
  }

  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    shape(this)
  }

  override fun onDestroy() {
    super.onDestroy()
    release(this)
  }

  override fun onWebViewCreate(webView: WebView) = prepare(this, webView, (webView as RustWebView).id)

  override fun dispatchKeyEvent(event: KeyEvent) = turnPage(this, event) || super.dispatchKeyEvent(event)

  override fun onWebViewHistoryChanged(webView: WebView) {
    super.onWebViewHistoryChanged(webView)
    takeBack(this, webView)
  }
}
