package org.lorelearn.app

import android.appwidget.AppWidgetManager
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.webkit.WebView
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.json.JSONObject

/** Talks only to Lore's own page, never to a frame or another site. */
class WidgetBridge(private val context: Context) {
  private var page: JavaScriptReplyProxy? = null
  private var ready = false
  private var path = ""
  private var course = ""

  fun attach(view: WebView) {
    if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) return
    val origins = setOf("http://tauri.localhost", "https://tauri.localhost")
    WebViewCompat.addWebMessageListener(view, "LoreWidgets", origins) { _, message, _: Uri, isMainFrame, reply ->
      if (!isMainFrame) return@addWebMessageListener
      page = reply
      val json = runCatching { JSONObject(message.data.orEmpty()) }.getOrNull() ?: return@addWebMessageListener
      when (json.optString("type")) {
        "snapshot" -> { Store.saveSnapshot(context, json.toString()); Render.updateAll(context) }
        "ready" -> { ready = true; send() }
        "applied" -> { Store.dropReviews(context, json.getJSONArray("ids")); Render.updateAll(context) }
        "pin" -> pin(json.optString("kind"))
      }
    }
  }

  /** A widget tap that opened or returned to the app. */
  fun open(intent: Intent?) {
    path = intent?.getStringExtra("path").orEmpty()
    course = intent?.getStringExtra("course").orEmpty()
    if (ready) send()
  }

  fun resume() { if (ready) send() }

  private fun send() {
    val reviews = Store.reviews(context)
    if (path.isEmpty() && reviews.length() == 0) return
    page?.postMessage(JSONObject().put("type", "open").put("path", path).put("course", course).put("reviews", reviews).toString())
    path = ""
    course = ""
  }

  private fun pin(name: String) {
    val kind = Kind.entries.find { it.name.equals(name, true) || (name == "quick" && it == Kind.QUICK) } ?: return
    val manager = AppWidgetManager.getInstance(context)
    if (android.os.Build.VERSION.SDK_INT >= 26 && manager.isRequestPinAppWidgetSupported)
      manager.requestPinAppWidget(ComponentName(context, kind.provider), null, null)
  }
}
