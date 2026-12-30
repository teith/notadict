package io.github.teith.notadict

import android.content.Intent
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import dict.host.Lasting
import dict.host.away
import dict.host.back
import dict.host.begin
import dict.host.cover
import dict.host.edges
import dict.host.expect
import dict.host.forgetGroup
import dict.host.leave
import dict.host.renew

class MainActivity : PageActivity(), Lasting {
  override fun onCreate(savedInstanceState: Bundle?) {
    begin(this, App.LIBRARY)
    if (savedInstanceState != null) forgetGroup(this)
    expect(this)
    // The bars of the system too: light ones over a dark page would still blink.
    val dark = cover(this) { id }
    if (Build.VERSION.SDK_INT >= 29) edges(this, dark)
    else {
      // Before Android 8 the buttons are always white and need a shade, the usual one of
      // enableEdgeToEdge: over a dark page too, for the theme may change while the app is open.
      val shade = Color.argb(0x80, 0x1b, 0x1b, 0x1b)
      val bars = if (dark) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, shade)
      enableEdgeToEdge(bars, if (Build.VERSION.SDK_INT < 26) SystemBarStyle.dark(shade) else bars)
    }
    super.onCreate(savedInstanceState)
  }

  override fun onNewIntent(intent: Intent) {
    setIntent(intent)
    super.onNewIntent(intent)
    renew(this)
  }

  override fun onStart() {
    super.onStart()
    back()
  }

  override fun onStop() {
    away(this)
    super.onStop()
  }

  override fun onDestroy() {
    leave(this)
    super.onDestroy()
  }

  /** Rust takes it for a window that Android has made anew, and makes the page at once. */
  override fun again() = Rust.onCreate(this)
}
