package org.lorelearn.app

import android.content.Intent
import android.os.Bundle
import android.webkit.WebView
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  private val widgets by lazy { WidgetBridge(applicationContext) }

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    if (savedInstanceState == null) widgets.open(intent)
  }

  override fun onWebViewCreate(webView: WebView) {
    widgets.attach(webView)
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    widgets.open(intent)
  }

  override fun onResume() {
    super.onResume()
    widgets.resume()
    // Picks up a phone theme or date change the widgets have not seen.
    Render.updateAll(applicationContext)
  }
}
