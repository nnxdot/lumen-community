package fyi.nnx.lumen.next

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.OpenableColumns
import android.webkit.WebView
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import org.json.JSONObject
import java.util.UUID
import java.io.ByteArrayOutputStream

internal class IncomingFiles(private val app:Activity) {
  private var pending: Pair<String,List<Uri>>? = null

  @Suppress("DEPRECATION")
  fun receive(intent:Intent):String {
    pending = null
    val uris = runCatching {
      when(intent.action) {
        Intent.ACTION_SEND_MULTIPLE -> intent.getParcelableArrayListExtra<Uri>(Intent.EXTRA_STREAM)?.toList()
        else -> listOfNotNull(intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM))
      }.orEmpty()
    }.getOrDefault(emptyList())
    if (uris.isEmpty()) return ""
    val token = UUID.randomUUID().toString()
    pending = token to uris.take(11)
    return token
  }

  fun install(view:WebView) {
    if(!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_LISTENER)) return
    val origins = setOf("http://tauri.localhost","https://tauri.localhost")
    WebViewCompat.addWebMessageListener(view,"LumenHome",origins) { _,msg,_,main,_ ->
      if(main) runCatching { HomeWidget.update(app, JSONObject(msg.data ?: "")) }
    }
    if(!WebViewFeature.isFeatureSupported(WebViewFeature.WEB_MESSAGE_ARRAY_BUFFER)) return
    WebViewCompat.addWebMessageListener(view,"LumenIncoming",origins) { _,msg,_,main,port ->
      if(!main) return@addWebMessageListener
      val item = pending
      if(item==null || msg.data!=item.first) {
        port.postMessage("expired")
        return@addWebMessageListener
      }
      pending=null
      Thread {
        try {
          require(item.second.size<=10)
          var budget = 20 * 1024 * 1024
          val resolver = app.contentResolver
          for((i,uri) in item.second.withIndex()) {
            require(uri.scheme=="content" && uri.authority?.startsWith(app.packageName)!=true)
            val mime = resolver.getType(uri) ?: error("type")
            require(mime in setOf("image/png","image/jpeg","image/gif","image/webp","image/heic","image/avif","application/pdf"))
            val name = resolver.query(uri,arrayOf(OpenableColumns.DISPLAY_NAME),null,null,null)?.use {
              if(it.moveToFirst()) it.getString(0) else null
            }?.substringAfterLast('/')?.substringAfterLast('\\')?.filterNot { it.isISOControl() }?.take(150)
            val header = JSONObject().put("type",mime).put("name", name?.ifBlank { null } ?: "shared-$i.${mime.substringAfter('/')}").toString()
            val out = ByteArrayOutputStream()
            out.write((header+"\n").toByteArray())
            requireNotNull(resolver.openInputStream(uri)).use { stream ->
              val buffer=ByteArray(65536)
              while(true) {
                val n=stream.read(buffer)
                if(n<0) break
                budget-=n
                require(budget>=0)
                out.write(buffer,0,n)
              }
            }
            val data = out.toByteArray()
            app.runOnUiThread { port.postMessage(data) }
          }
          app.runOnUiThread { port.postMessage("done") }
        } catch(_: Exception) { app.runOnUiThread { port.postMessage("failed") } }
      }.start()
    }
  }
}
