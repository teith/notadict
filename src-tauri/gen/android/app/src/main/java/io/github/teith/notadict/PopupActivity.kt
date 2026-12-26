package io.github.teith.notadict

import android.app.Activity
import android.content.Intent
import android.content.res.Configuration
import android.content.res.Resources
import android.os.Bundle
import dict.host.Popup
import dict.host.adopt
import dict.host.begin
import dict.host.cover
import dict.host.expect
import dict.host.leave
import dict.host.renew
import dict.host.shape

/** Words from other apps, in a window over them. */
class PopupActivity : PageActivity(), Popup {
  @Volatile override var heir: Activity? = null
  private var staying = false

  override fun onCreate(savedInstanceState: Bundle?) {
    begin(this, App.LIBRARY)
    expect(this)
    val spare = adopt(this, savedInstanceState)
    cover(this, if (spare == null) ({ id }) else null)
    spare?.ask(this)
    super.onCreate(savedInstanceState)
    shape(this)
    spare?.moveIn(this)
  }

  override fun onNewIntent(intent: Intent) {
    setIntent(intent)
    super.onNewIntent(intent)
    renew(this)
  }

  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    shape(this)
  }

  override fun onDestroy() {
    staying = leave(this)
    super.onDestroy()
    staying = false
  }

  // This window may be closed while its page lives on in another one, see Spare.kt.

  /** Rust drops whatever belongs to a window that does not say so when it is destroyed. */
  override fun isChangingConfigurations() = staying || super.isChangingConfigurations()

  override fun forget(name: String) {
    Rust.onDestroy(this)
    Rust.onWebviewDestroy(this, name)
  }

  override fun getSystemService(name: String): Any? = heir?.getSystemService(name) ?: super.getSystemService(name)

  override fun getResources(): Resources = heir?.resources ?: super.getResources()

  override fun getTheme(): Resources.Theme = heir?.theme ?: super.getTheme()

  override fun isFinishing() = heir?.isFinishing ?: super.isFinishing()

  override fun isDestroyed() = heir?.isDestroyed ?: super.isDestroyed()

  override fun startActivity(intent: Intent, options: Bundle?) {
    heir?.startActivity(intent, options) ?: super.startActivity(intent, options)
  }
}
