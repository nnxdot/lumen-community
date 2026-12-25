package fyi.nnx.lumen.next

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.net.Uri
import android.webkit.WebView
import androidx.core.content.FileProvider
import androidx.webkit.JavaScriptReplyProxy
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.json.JSONObject
import java.io.File
import kotlin.concurrent.thread

/** Only the top-level app may write an image to the clipboard or open the system file picker.
 * No paths, clipboard reads, or general storage permissions are exposed to the page. */
internal class PictureActions(private val activity: Activity, private val launch: (Intent) -> Unit) {
  private var pending: Pair<ByteArray, Int>? = null
  private var reply: JavaScriptReplyProxy? = null

  fun install(view: WebView) {
    if (!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER) ||
        !WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_ARRAY_BUFFER)) return
    val origins = setOf("http://tauri.localhost", "https://tauri.localhost")
    WebViewCompat.addWebMessageListener(view, "LumenPictures", origins) { _, msg, _, main, port ->
      if (!main) return@addWebMessageListener
      if (reply != null) {
        port.postMessage("busy")
        return@addWebMessageListener
      }
      reply = port
      try {
        // shell/pictures.ts: a short UTF-8 JSON line followed by the original bytes.
        val bytes = requireNotNull(msg.arrayBuffer)
        val start = bytes.indexOf(10.toByte()) + 1
        require(start in 2..4096 && bytes.size - start in 0..64 * 1024 * 1024)
        val header = JSONObject(String(bytes, 0, start - 1, Charsets.UTF_8))
        when (header.getString("action")) {
          "copy" -> copy(bytes, start)
          "save" -> {
            val name = header.getString("name").substringAfterLast('/').substringAfterLast('\\')
              .filterNot { it.isISOControl() }.trim().trimStart('.').take(160).ifBlank { "download" }
            val mime = header.getString("mime").takeIf { it.matches(Regex("[a-zA-Z0-9.+_-]+/[a-zA-Z0-9.+_-]+")) }
            pending = bytes to start
            launch(Intent(Intent.ACTION_CREATE_DOCUMENT).apply {
              addCategory(Intent.CATEGORY_OPENABLE)
              type = mime ?: "application/octet-stream"
              putExtra(Intent.EXTRA_TITLE, name)
            })
          }
          else -> finish("error")
        }
      } catch (_: Exception) { finish("error") }
    }
  }

  private fun finish(result: String) {
    pending = null
    val port = reply
    reply = null
    try { port?.postMessage(result) } catch (_: Exception) { /* page closed */ }
  }

  fun selected(uri: Uri?) {
    val (bytes, start) = pending ?: return
    pending = null
    if (uri == null) return finish("cancel")
    thread {
      val result = try {
        requireNotNull(activity.contentResolver.openOutputStream(uri, "wt")).use {
          it.write(bytes, start, bytes.size - start)
        }
        "ok"
      } catch (_: Exception) { "error" }
      activity.runOnUiThread { finish(result) }
    }
  }

  private fun copy(bytes: ByteArray, start: Int) {
    val magic = byteArrayOf(-119, 80, 78, 71, 13, 10, 26, 10)
    require(bytes.size - start > magic.size && magic.indices.all { bytes[start + it] == magic[it] })
    thread {
      val file = try {
        val dir = File(activity.cacheDir, "clipboard").apply { mkdirs() }
        // Keep copied URIs readable after the viewer closes. Bound the cache across repeated copies.
        dir.listFiles()?.sortedByDescending { it.lastModified() }?.forEachIndexed { i, f ->
          if (i >= 2 || System.currentTimeMillis() - f.lastModified() > 86_400_000L) f.delete()
        }
        File.createTempFile("picture-", ".png", dir).also { f ->
          f.outputStream().use { it.write(bytes, start, bytes.size - start) }
        }
      } catch (_: Exception) { null }
      activity.runOnUiThread {
        try {
          val uri = FileProvider.getUriForFile(activity, activity.packageName + ".fileprovider", requireNotNull(file))
          val clip = ClipData.newUri(activity.contentResolver, "Picture", uri)
          activity.getSystemService(ClipboardManager::class.java).setPrimaryClip(clip)
          finish("ok")
        } catch (_: Exception) { finish("error") }
      }
    }
  }
}
