package fyi.nnx.lumen.next

import java.io.ByteArrayOutputStream
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Round 16 (lane android): the crash note's readers, without a phone. */
class CrashNoteTest {
  // A tiny protobuf writer, enough for a tombstone's fields.
  private class Pb {
    val out = ByteArrayOutputStream()
    fun varint(v: Long) {
      var x = v
      while (true) {
        if (x and 0x7fL.inv() == 0L) { out.write(x.toInt()); return }
        out.write(((x and 0x7f) or 0x80).toInt())
        x = x ushr 7
      }
    }
    fun int(field: Int, v: Long) = apply { varint((field.toLong() shl 3) or 0); varint(v) }
    fun bytes(field: Int, b: ByteArray) = apply { varint((field.toLong() shl 3) or 2); varint(b.size.toLong()); out.write(b) }
    fun str(field: Int, s: String) = bytes(field, s.toByteArray())
    fun msg(field: Int, m: Pb) = bytes(field, m.out.toByteArray())
    fun fixed64(field: Int) = apply { varint((field.toLong() shl 3) or 1); out.write(ByteArray(8)) }
  }

  private fun frame(fn: String, file: String) = Pb().int(1, 0x1234).str(4, fn).int(5, 12).str(6, file)

  @Test
  fun a_tombstone_says_its_signal_abort_and_the_crashing_threads_frames() {
    val crashing = Pb().int(1, 3471).str(2, "lumen-notices")
      .msg(4, frame("abort", "/apex/com.android.runtime/lib64/bionic/libc.so"))
      .msg(4, frame("__fortify_fatal", "/apex/com.android.runtime/lib64/bionic/libc.so"))
      .msg(4, frame("Java_fyi_nnx_lumen_next_StayNative_next", "/data/app/~~x/base.apk!lib/arm64-v8a/liblumen_next_lib.so"))
    val other = Pb().int(1, 3500).str(2, "other").msg(4, frame("poll", "libc.so"))
    val t = Pb()
      .int(5, 3471).int(6, 3471).fixed64(30)
      .msg(10, Pb().int(1, 6).str(2, "SIGABRT"))
      .str(14, "FORTIFY: pthread_mutex_lock called on a destroyed mutex (0x7a2e002cd8)")
      .msg(16, Pb().int(1, 3500).msg(2, other))
      .msg(16, Pb().int(1, 3471).msg(2, crashing))
    val r = Tombstone.read(t.out.toByteArray().inputStream())!!
    assertEquals("SIGABRT", r.signal)
    assertEquals("FORTIFY: pthread_mutex_lock called on a destroyed mutex (…)", CrashNote.scrubAbort(r.abort!!))
    assertEquals("libc.so!abort < libc.so!__fortify_fatal < liblumen_next_lib.so!Java_fyi_nnx_lumen_next_StayNative_next", r.frames)
  }

  @Test
  fun a_broken_tombstone_reads_as_little_as_it_holds() {
    val r = Tombstone.read(byteArrayOf(0x52, 0x7f, 0x01).inputStream())!!
    assertEquals("", r.signal)
    assertNull(r.abort)
    assertNull(r.frames)
  }

  @Test
  fun an_abort_message_loses_addresses_paths_and_quoted_values() {
    val s = CrashNote.scrubAbort("panicked at /home/dev/src/a.rs: called unwrap on 'the secret' at 0xdeadbeef\nsecond line")
    assertFalse(s.contains("sam") || s.contains("secret") || s.contains("dead") || s.contains("second"))
    assertTrue(s, s.startsWith("panicked at ‹a path›"))
  }

  @Test
  fun an_anr_trace_gives_the_main_threads_first_frames() {
    val trace = """
      ----- pid 3471 at 2026-12-01 14:28:45 -----
      "Signal Catcher" daemon prio=10 tid=2 Runnable
        at java.lang.Object.wait(Native method)

      "main" prio=5 tid=1 Native
        | group="main" sCount=1
        at android.webkit.WebView.<init>(WebView.java:410)
        at fyi.nnx.lumen.next.RustWebView.<init>(RustWebView.kt:19)
        at fyi.nnx.lumen.next.MainActivity.onCreate(MainActivity.kt:180)
        at android.app.Activity.performCreate(Activity.java:9000)

      "lumen-notices" daemon prio=5 tid=20 Native
    """.trimIndent()
    assertEquals(
      "WebView.<init> (WebView.java:410) < RustWebView.<init> (RustWebView.kt:19) < MainActivity.onCreate (MainActivity.kt:180)",
      CrashNote.anrMain(trace.byteInputStream()),
    )
    // Inside the WebView's own shortened code: its top frame, then where the app's code called it.
    val webview = """
      "main" prio=5 tid=1 Native
        at J.N._Z_I(Native method)
        at WV.zy.d(chromium-TrichromeWebViewGoogle6432.aab-stable-694313732:49)
        at WV.zy.c(chromium-TrichromeWebViewGoogle6432.aab-stable-694313732:13)
        at android.webkit.WebView.<init>(WebView.java:445)
        at fyi.nnx.lumen.next.RustWebView.<init>(RustWebView.kt:19)
    """.trimIndent()
    assertEquals("N._Z_I (Native method) < WebView.<init> (WebView.java:445) < RustWebView.<init> (RustWebView.kt:19)", CrashNote.anrMain(webview.byteInputStream()))
    assertNull(CrashNote.anrMain("no threads here".byteInputStream()))
  }

  @Test
  fun a_java_error_is_named_by_kind_and_place_never_its_message() {
    val e = IllegalStateException("the thread called 'Secret plans' failed", RuntimeException("inner text"))
    e.stackTrace = arrayOf(
      StackTraceElement("android.app.ActivityThread", "handle", "ActivityThread.java", 10),
      StackTraceElement("fyi.nnx.lumen.next.StayService", "onCreate", "Stay.kt", 176),
    )
    val frames = CrashNote.frames(e.stackTrace)
    assertEquals("StayService.onCreate (Stay.kt:176)", frames)
    assertEquals("the main thread", CrashNote.threadKind("main"))
    assertEquals("the notices thread", CrashNote.threadKind("lumen-notices"))
    assertEquals("a thread", CrashNote.threadKind(""))
    // A panic's first words keep their code; quoted values still go.
    assertEquals("called `Result::unwrap()` on an `Err` value", CrashNote.scrubAbort("called `Result::unwrap()` on an `Err` value", keepCode = true))
    assertEquals("‹…› at ‹a path›", CrashNote.scrubAbort("'secret' at /data/user/0/x", keepCode = true))
    assertEquals("a background thread", CrashNote.threadKind("OkHttp Dispatcher for someone@example.com"))
  }
}
