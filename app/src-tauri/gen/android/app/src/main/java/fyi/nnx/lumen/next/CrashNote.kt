package fyi.nnx.lumen.next

import android.app.ActivityManager
import android.app.ApplicationExitInfo
import android.content.Context
import android.os.Build
import android.webkit.RenderProcessGoneDetail
import java.io.File
import java.io.InputStream
import org.json.JSONArray
import org.json.JSONObject

/**
 * Round 16 (lane android): a short note of how the app last went wrong on this phone, kept in the app's own files
 * folder, which Settings → Health and "Copy details for a report" show next time (docs/HEALTH.md). It holds what went
 * wrong and where in the code (a class, a function, a file and line), never a name, a path, an address or any text
 * from a thread: an error's own message is not kept, only its kind.
 *
 * Four sources:
 * - a Java or Kotlin error no code caught (the default uncaught handler, written before the app goes);
 * - a Rust panic (the shell's panic hook writes `crash-panic.json` beside it, read here at the next start);
 * - the page's renderer gone (RustWebViewClient.onRenderProcessGone, BuildTask.kt adds the method);
 * - what Android itself says of the last ends of the process (ApplicationExitInfo, Android 11 and newer): a native
 *   crash with its signal, abort message and top frames from the tombstone, an ANR with the main thread's top frames,
 *   a kill for memory. Read once per start, only those newer than the last one read.
 */
object CrashNote {
  private const val FILE = "crash-notes.json"
  const val PANIC_FILE = "crash-panic.json"
  private const val PREFS = "lumen-shell"
  private const val EXIT_SEEN = "crashExitSeen"
  const val MOST = 10
  @Volatile private var installed = false
  @Volatile private var version = "?"

  /** First thing in any process that runs the app's code: the activity, Stay connected, the check, a notice's key. */
  fun install(context: Context) {
    if (installed) return
    synchronized(this) {
      if (installed) return
      installed = true
    }
    val app = context.applicationContext
    version = try {
      val p = app.packageManager.getPackageInfo(app.packageName, 0)
      "${p.versionName} (${if (Build.VERSION.SDK_INT >= 28) p.longVersionCode else 0})"
    } catch (_: Throwable) { "?" }
    val before = Thread.getDefaultUncaughtExceptionHandler()
    Thread.setDefaultUncaughtExceptionHandler { t, e ->
      try { add(app, java(t, e, System.currentTimeMillis())) } catch (_: Throwable) {}
      before?.uncaughtException(t, e)
    }
    try { CrashNative.setDir(app.filesDir.absolutePath) } catch (_: Throwable) {}
    // Off the main thread: Android's own records may take a moment to read.
    Thread({ try { collect(app) } catch (_: Throwable) {} }, "lumen-crash-note").start()
  }

  /** What the page shows (Bridge.crashNotes): the notes, newest first, as JSON. */
  fun read(context: Context): String = synchronized(this) { load(context).toString() }

  fun clear(context: Context) = synchronized(this) { save(context, JSONArray()) }

  /** The page's renderer went (RustWebViewClient.onRenderProcessGone): noted; the activity decides what to do. */
  fun rendererGone(context: Context, detail: RenderProcessGoneDetail?) {
    val crashed = detail?.didCrash() == true
    val words = if (crashed) "The page's renderer crashed" else "Android closed the page's renderer (memory)"
    add(context, note("renderer", System.currentTimeMillis(), words, null))
  }

  // ---------- the records ----------

  fun note(kind: String, at: Long, words: String, place: String?): JSONObject = JSONObject()
    .put("id", "android-$kind-${at.toString(36)}")
    .put("at", at)
    .put("kind", kind)
    .put("words", words.take(300))
    .apply { if (!place.isNullOrEmpty()) put("place", place.take(300)) }
    .put("version", version)

  /** An uncaught error: its kind and where (no message: it may hold anything). */
  fun java(t: Thread?, e: Throwable, at: Long): JSONObject {
    var root: Throwable = e
    var n = 0
    while (root.cause != null && root.cause !== root && n < 8) { root = root.cause!!; n++ }
    val name = if (root === e) e.javaClass.simpleName else "${e.javaClass.simpleName} from ${root.javaClass.simpleName}"
    val thread = threadKind(t?.name)
    return note("java", at, "The app stopped: $name on $thread", frames(root.stackTrace))
  }

  /** A thread's kind, not its name (a name may be anything a library chose). */
  fun threadKind(name: String?): String = when {
    name == "main" -> "the main thread"
    name.isNullOrEmpty() -> "a thread"
    name.startsWith("lumen-") -> "the ${name.removePrefix("lumen-")} thread"
    else -> "a background thread"
  }

  /** The first frames of the app's own code (or the first frames at all), as Class.method (File:line). */
  fun frames(stack: Array<StackTraceElement>): String {
    val own = stack.filter { it.className.startsWith("fyi.nnx.lumen") || it.className.startsWith("app.tauri") }
    val shown = (own.ifEmpty { stack.toList() }).take(3)
    return shown.joinToString(" < ") { f ->
      val cls = f.className.substringAfterLast('.')
      val where = if (f.fileName != null && f.lineNumber > 0) " (${f.fileName}:${f.lineNumber})" else ""
      "$cls.${f.methodName}$where"
    }
  }

  @Synchronized
  fun add(context: Context, n: JSONObject) {
    val all = load(context)
    // The same thing again within a minute is one record.
    val first = all.optJSONObject(0)
    if (first != null && first.optString("words") == n.optString("words") && first.optString("place") == n.optString("place") &&
      n.optLong("at") - first.optLong("at") in 0..60_000) return
    val out = JSONArray().put(n)
    for (i in 0 until minOf(all.length(), MOST - 1)) out.put(all.get(i))
    save(context, out)
  }

  private fun file(context: Context) = File(context.applicationContext.filesDir, FILE)

  private fun load(context: Context): JSONArray = try {
    val f = file(context)
    if (f.isFile && f.length() < 256 * 1024) JSONArray(f.readText()) else JSONArray()
  } catch (_: Throwable) { JSONArray() }

  private fun save(context: Context, a: JSONArray) {
    try {
      val f = file(context)
      val tmp = File(f.parentFile, "$FILE.tmp")
      tmp.writeText(a.toString())
      if (!tmp.renameTo(f)) { f.writeText(a.toString()); tmp.delete() }
    } catch (_: Throwable) {}
  }

  // ---------- at a start: a panic's note, and Android's own records ----------

  private fun collect(app: Context) {
    // The shell's panic hook (src-tauri/src/crash_note.rs): one JSON object per line.
    val panic = File(app.filesDir, PANIC_FILE)
    if (panic.isFile) {
      try {
        panic.readLines().takeLast(MOST).forEach { line ->
          val o = try { JSONObject(line) } catch (_: Exception) { null } ?: return@forEach
          // The shell already cut it at its first colon (crash_note.rs); code in backticks is kept.
          val what = scrubAbort(o.optString("what"), keepCode = true).let { if (it.isEmpty()) "" else " ($it)" }
          add(app, note("panic", o.optLong("at"), "A Rust panic$what on ${threadKind(o.optString("thread"))}", o.optString("place")))
        }
      } catch (_: Throwable) {}
      panic.delete()
    }
    if (Build.VERSION.SDK_INT < 30) return
    val am = app.getSystemService(ActivityManager::class.java) ?: return
    val prefs = app.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
    val seen = prefs.getLong(EXIT_SEEN, 0L)
    val exits = try { am.getHistoricalProcessExitReasons(app.packageName, 0, 16) } catch (_: Throwable) { return }
    var newest = seen
    for (x in exits.sortedBy { it.timestamp }) {
      if (x.timestamp <= seen) continue
      newest = maxOf(newest, x.timestamp)
      // The first start after an install has no record of its own to compare with: only record what is fresh.
      if (seen == 0L && System.currentTimeMillis() - x.timestamp > 24 * 3600_000L) continue
      exitNote(x)?.let { add(app, it) }
    }
    if (newest != seen) prefs.edit().putLong(EXIT_SEEN, newest).apply()
  }

  private fun exitNote(x: ApplicationExitInfo): JSONObject? {
    val front = x.importance <= ActivityManager.RunningAppProcessInfo.IMPORTANCE_VISIBLE
    val where = if (front) "in front" else "in the background"
    val mb = if (x.pss > 0) ", using ${x.pss / 1024} MB" else ""
    return when (x.reason) {
      // The uncaught handler already wrote this one with its frames; Android's record adds nothing it may keep.
      ApplicationExitInfo.REASON_CRASH -> null
      ApplicationExitInfo.REASON_CRASH_NATIVE -> {
        val t = if (Build.VERSION.SDK_INT >= 31) try { x.traceInputStream?.use { Tombstone.read(it) } } catch (_: Throwable) { null } else null
        val sig = t?.signal?.takeIf { it.isNotEmpty() } ?: "a signal"
        val abort = t?.abort?.let { ": ${scrubAbort(it)}" } ?: ""
        note("native", x.timestamp, "The app stopped in native code ($sig) $where$abort", t?.frames)
      }
      ApplicationExitInfo.REASON_ANR -> {
        val top = if (Build.VERSION.SDK_INT >= 30) try { x.traceInputStream?.use { anrMain(it) } } catch (_: Throwable) { null } else null
        note("anr", x.timestamp, "Android stopped the app: it was not responding $where", top)
      }
      ApplicationExitInfo.REASON_LOW_MEMORY -> note("memory", x.timestamp, "Android closed the app to free memory $where$mb", null)
      ApplicationExitInfo.REASON_EXCESSIVE_RESOURCE_USAGE -> note("resources", x.timestamp, "Android closed the app for using too much $where$mb", null)
      ApplicationExitInfo.REASON_INITIALIZATION_FAILURE -> note("start", x.timestamp, "The app failed to start", null)
      ApplicationExitInfo.REASON_SIGNALED ->
        // A kill while in front is worth knowing (a kill in the background is how Android ends any app).
        if (front && x.status != 9) note("signal", x.timestamp, "The app was ended by signal ${x.status} in front$mb", null) else null
      ApplicationExitInfo.REASON_EXIT_SELF ->
        if (x.status != 0) note("exit", x.timestamp, "The app ended itself with code ${x.status} $where", null) else null
      else -> null
    }
  }

  /** An abort message without its addresses and numbers (FORTIFY's, a Rust panic's first words). */
  fun scrubAbort(s: String, keepCode: Boolean = false): String = s.lineSequence().first()
    .replace(Regex("0x[0-9a-fA-F]+"), "…")
    .replace(Regex("(?:/[^\\s'\"`:)]+)+"), "‹a path›")
    .replace(Regex(if (keepCode) "[\"'][^\"']{0,200}[\"']" else "[\"'`][^\"'`]{0,200}[\"'`]"), "‹…›")
    .take(160)

  /**
   * The main thread in an ANR's text trace ("at Class.method(File:line)"): its top frame, then the first frames that
   * say whose code it was in (the WebView's, Tauri's or the app's; the WebView's own are shortened past reading).
   */
  fun anrMain(input: InputStream): String? {
    val text = input.bufferedReader().readText().take(2 shl 20)
    val start = text.indexOf("\"main\"")
    if (start < 0) return null
    val all = text.substring(start).lineSequence().drop(1)
      .takeWhile { it.isNotBlank() }
      .mapNotNull { Regex("""^\s+at (\S+)\(([^)]*)\)""").find(it)?.groupValues }
      .take(60).toList()
    if (all.isEmpty()) return null
    fun shown(g: List<String>) = g[1].split('.').takeLast(2).joinToString(".") + " (" + g[2].substringAfterLast('/') + ")"
    val own = all.indexOfFirst { g -> listOf("fyi.nnx.", "app.tauri.", "android.webkit.").any { g[1].startsWith(it) } }
    val picked = if (own <= 0) all.take(3) else listOf(all[0]) + all.drop(own).take(2)
    return picked.joinToString(" < ") { shown(it) }
  }
}

/** The shell's panic hook learns where to write (src-tauri/src/crash_note.rs). */
object CrashNative {
  init {
    System.loadLibrary("lumen_next_lib")
  }

  external fun setDir(dir: String)
}

/**
 * Just enough of Android's tombstone (system/core/debuggerd/proto/tombstone.proto) to say why: the signal's name
 * (Signal.name, field 2 of field 10), the abort message (14) and the crashing thread's (6) first frames: each frame's
 * function (BacktraceFrame.function_name, 4) and library file's name (6), from Thread.current_backtrace (4) in the
 * threads map (16).
 */
object Tombstone {
  class Read(val signal: String, val abort: String?, val frames: String?)

  fun read(input: InputStream): Read? {
    val b = input.readBytes()
    var tid = -1L
    var signal = ""
    var abort: String? = null
    val threads = HashMap<Long, ByteArray>()
    for ((field, v) in fields(b)) {
      when (field) {
        6 -> tid = v as Long
        10 -> for ((f, s) in fields(v as ByteArray)) if (f == 2) signal = String(s as ByteArray)
        14 -> abort = String(v as ByteArray).ifEmpty { null }
        16 -> {
          var key = -1L
          var value: ByteArray? = null
          for ((f, s) in fields(v as ByteArray)) {
            if (f == 1) key = s as Long
            if (f == 2) value = s as ByteArray
          }
          if (value != null) threads[key] = value
        }
      }
    }
    val thread = threads[tid]
    val frames = thread?.let { t ->
      fields(t).filter { it.first == 4 }.take(4).map { (_, fr) ->
        var fn = ""
        var file = ""
        for ((f, s) in fields(fr as ByteArray)) {
          if (f == 4) fn = String(s as ByteArray)
          if (f == 6) file = String(s as ByteArray).substringAfterLast('/').substringBefore('!')
        }
        if (fn.isEmpty()) file else "$file!${fn.take(80)}"
      }.filter { it.isNotEmpty() }.joinToString(" < ").ifEmpty { null }
    }
    return Read(signal, abort, frames)
  }

  /** A message's fields in order: a varint as Long, a length-delimited one as bytes; others skipped. */
  fun fields(b: ByteArray): List<Pair<Int, Any>> {
    val out = ArrayList<Pair<Int, Any>>()
    var i = 0
    fun varint(): Long {
      var r = 0L
      var shift = 0
      while (i < b.size) {
        val c = b[i++].toInt() and 0xff
        r = r or ((c and 0x7f).toLong() shl shift)
        if (c and 0x80 == 0) return r
        shift += 7
        if (shift > 63) break
      }
      return r
    }
    while (i < b.size) {
      val key = varint()
      val field = (key ushr 3).toInt()
      when ((key and 7).toInt()) {
        0 -> out.add(field to varint())
        1 -> i += 8
        2 -> {
          val n = varint().toInt()
          if (n < 0 || i + n > b.size) return out
          out.add(field to b.copyOfRange(i, i + n))
          i += n
        }
        5 -> i += 4
        else -> return out
      }
    }
    return out
  }
}
