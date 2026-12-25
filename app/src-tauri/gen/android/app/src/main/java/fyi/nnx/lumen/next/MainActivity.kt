package fyi.nnx.lumen.next

import android.Manifest
import android.app.KeyguardManager
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.PackageManager
import android.content.res.Configuration
import android.graphics.drawable.ColorDrawable
import android.graphics.Color
import android.net.ConnectivityManager
import android.net.Network
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import android.view.View
import android.view.ViewGroup
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.content.ContextCompat
import androidx.core.graphics.Insets
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.updatePadding

class MainActivity : TauriActivity() {
  private var network: ConnectivityManager.NetworkCallback? = null
  // A locked screen shows no thread's title and no command (docs/NOTIFY.md): the shell is told when the screen locks
  // (it goes off) and when it is unlocked, and swaps its notices' words in place.
  private val lock = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      when (intent.action) {
        Intent.ACTION_SCREEN_OFF -> nativeLocked(true)
        Intent.ACTION_USER_PRESENT -> nativeLocked(false)
      }
    }
  }
  private var listening = false
  private var web: WebView? = null
  // Round 13 (10): the fold of a foldable, for the page's book mode and tabletop (Hinge.kt).
  // Made on first use (onStart), once the activity has its context.
  private val hinge by lazy { Hinge(this, { web }) { json -> web?.evaluateJavascript("window.__lumenFold && window.__lumenFold($json)", null) } }
  private val picturePicker = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) {
    pictures.selected(if (it.resultCode == RESULT_OK) it.data?.data else null)
  }
  private val incoming = IncomingFiles(this)
  private val pictures: PictureActions = PictureActions(this) { picturePicker.launch(it) }
  // Save as Markdown (the shell's saveFile): the text waits here while Android's own document picker (Create) is open,
  // and is written to the document the person made. The page hears back through window.__lumenSaved.
  private var saving: String? = null
  private val create = registerForActivityResult(ActivityResultContracts.CreateDocument("text/markdown")) { uri ->
    val text = saving
    saving = null
    val ok = uri != null && text != null && try {
      contentResolver.openOutputStream(uri, "wt")?.use { it.write(text.toByteArray(Charsets.UTF_8)) } != null
    } catch (_: Exception) { false }
    web?.evaluateJavascript("window.__lumenSaved && window.__lumenSaved($ok)", null)
  }

  // Round 9, lane voice: the phone's own speech for the page (Speech.kt), and the system's prompt for the microphone,
  // shown the first time she presses the mic key.
  private var speech: Speech? = null
  private var micAnswer: ((Boolean) -> Unit)? = null
  private val micAsk = registerForActivityResult(ActivityResultContracts.RequestPermission()) { ok ->
    micAnswer?.invoke(ok)
    micAnswer = null
  }

  // Round 15: Stay connected's setup, in order: Android's question for notices (13 and newer), then its question for
  // battery use Unrestricted; each answer is read from Android itself afterwards, never assumed.
  private var stayAsking = false
  private val stayNotices = registerForActivityResult(ActivityResultContracts.RequestPermission()) { _ -> stayBattery() }
  private val stayUnrestricted = registerForActivityResult(ActivityResultContracts.StartActivityForResult()) { _ -> stayDone() }

  private fun stayAsk() {
    if (stayAsking) return
    stayAsking = true
    Stay.markAsked(this)
    if (Build.VERSION.SDK_INT >= 33 && ContextCompat.checkSelfPermission(this, Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
      try {
        stayNotices.launch(Manifest.permission.POST_NOTIFICATIONS)
        return
      } catch (_: Exception) {}
    }
    stayBattery()
  }

  private fun stayBattery() {
    if (!Stay.unrestricted(this)) {
      for (i in Stay.batteryAsks(this)) {
        try {
          stayUnrestricted.launch(i)
          return
        } catch (_: Exception) {}
      }
    }
    stayDone()
  }

  private fun stayDone() {
    stayAsking = false
    Stay.sync(this)
    web?.evaluateJavascript("window.__lumenStay && window.__lumenStay(${Stay.state(this)})", null)
  }

  /** What the page may ask of Android itself: only this. */
  inner class Bridge {
    // The mime is the picker's own, set when it was made (text/markdown, the one kind saved).
    // The theme the person chose (polish 26: light, dark or system), told by the page each time it puts one on: kept,
    // so the next start colours the window and the bars before the page runs, and put on the bars at once.
    @JavascriptInterface
    fun setTheme(theme: String) {
      if (theme != "light" && theme != "dark" && theme != "system") return
      getSharedPreferences(PREFS, android.content.Context.MODE_PRIVATE).edit().putString(THEME, theme).apply()
      runOnUiThread { paintBars(); keepSplash() }
    }

    // Round 23 (lane nightstart, src/lib/theme/ground.ts): the ground of the look the page shows, in light and in
    // dark (#rrggbb), told when it changes: kept, so the next start paints the window, the splash and the web view in
    // it (a custom look synced from the computer, not only Next's light or dark), and the bars' icons follow it.
    @JavascriptInterface
    fun setGround(light: String, dark: String) {
      val l = groundColour(light) ?: return
      val d = groundColour(dark) ?: return
      getSharedPreferences(PREFS, android.content.Context.MODE_PRIVATE).edit().putInt(GROUND_LIGHT, l).putInt(GROUND_DARK, d).apply()
      runOnUiThread { paintBars(); keepSplash() }
    }

    // Stay connected (docs/NOTIFY.md): how it stands. Round 15: always on while paired, no switch; the first time,
    // the page asks Android for notices and the battery exemption (setupStay), and the answer comes back through
    // window.__lumenStay.
    @JavascriptInterface
    fun stayState(): String = Stay.state(this@MainActivity)

    @JavascriptInterface
    fun setupStay() {
      runOnUiThread { stayAsk() }
    }

    @JavascriptInterface
    fun openNotices() {
      runOnUiThread { Stay.openNotices(this@MainActivity) }
    }

    // Round 13 (10): the fold as it is now, for the page's start (Hinge.kt); "null" where there is none.
    @JavascriptInterface
    fun fold(): String = hinge.last

    // Round 16 (lane android): how the app last went wrong on this phone (CrashNote.kt), for Settings → Health and
    // Copy details for a report; and Clear there.
    @JavascriptInterface
    fun crashNotes(): String = CrashNote.read(this@MainActivity)

    @JavascriptInterface
    fun clearCrashNotes() = CrashNote.clear(this@MainActivity)

    @JavascriptInterface
    fun openBattery() {
      runOnUiThread { Stay.openBattery(this@MainActivity) }
    }

    // Round 9 (PLATFORM-24): a thread or a reply out through Android's own share sheet, as plain text.
    @JavascriptInterface
    fun shareText(title: String, text: String) {
      runOnUiThread {
        val send = android.content.Intent(android.content.Intent.ACTION_SEND).apply {
          type = "text/plain"
          putExtra(android.content.Intent.EXTRA_SUBJECT, title.take(200))
          putExtra(android.content.Intent.EXTRA_TEXT, text.take(200_000))
        }
        try { startActivity(android.content.Intent.createChooser(send, null)) } catch (_: Exception) {}
      }
    }

    @Suppress("UNUSED_PARAMETER")
    @JavascriptInterface
    fun saveText(name: String, mime: String, text: String) {
      runOnUiThread {
        saving = text
        try { create.launch(name.replace(Regex("[/\\\\:]"), "").take(120)) } catch (_: Exception) {
          saving = null
          web?.evaluateJavascript("window.__lumenSaved && window.__lumenSaved(false)", null)
        }
      }
    }
  }

  override fun onCreate(savedInstanceState: Bundle?) {
    // The page draws edge to edge, under the status and navigation bars; it keeps clear of them itself with
    // env(safe-area-inset-*) (the UI uses viewport-fit=cover). The bars' icons are dark over the light theme and light
    // over the dark one, and the window is the theme's ground until the page draws (paintBars).
    // Round 16 (lane android): the crash note first, so anything after it that goes wrong is kept.
    CrashNote.install(this)
    current = this
    paintBars()
    super.onCreate(savedInstanceState)
    // Round 16 (lane android): the shell builds once this thread is first free (src-tauri/src/main_idle.rs).
    try { android.os.Looper.myQueue().addIdleHandler { nativeMainIdle(); false } } catch (_: Throwable) {}
    nativeDeviceName(deviceName())
    // Push with the app closed (docs/PUSH.md): nothing in the default build.
    PushBackend.start(this)
    // The notices Rust posts (stay.rs), and Stay connected or the check every 15 minutes, as she chose.
    NoticeLoop.ensure(this)
    Stay.sync(this)
    noticeTapped(intent)
    // A change of network (Wi-Fi back, another network) makes the shell try the computer again at once.
    val cm = getSystemService(ConnectivityManager::class.java)
    val cb = object : ConnectivityManager.NetworkCallback() {
      override fun onAvailable(n: Network) = nativeNetworkChanged()
    }
    try {
      cm?.registerDefaultNetworkCallback(cb)
      network = cb
    } catch (_: Exception) {}
    try {
      val f = IntentFilter().apply {
        addAction(Intent.ACTION_SCREEN_OFF)
        addAction(Intent.ACTION_USER_PRESENT)
      }
      ContextCompat.registerReceiver(this, lock, f, ContextCompat.RECEIVER_NOT_EXPORTED)
      listening = true
    } catch (_: Exception) {}
    nativeLocked(locked())
  }

  override fun onStart() {
    super.onStart()
    hinge.start()
  }

  override fun onStop() {
    hinge.stop()
    super.onStop()
  }

  override fun onResume() {
    super.onResume()
    nativeLocked(locked())
    // Paired or forgotten since: the service and the check follow.
    Stay.sync(this)
  }

  private fun locked(): Boolean = try {
    getSystemService(KeyguardManager::class.java)?.isKeyguardLocked == true
  } catch (_: Exception) { false }

  /** The kept theme draws dark now: Dark, or Match the system with the system dark. */
  private fun dark(): Boolean {
    val t = getSharedPreferences(PREFS, android.content.Context.MODE_PRIVATE).getString(THEME, "light")
    return t == "dark" || (t == "system" && systemDark())
  }

  private fun systemDark() = (resources.configuration.uiMode and Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES

  /** Round 23 (lane nightstart): the ground of the look last shown in one mode (the page's setGround), else Next's. */
  private fun ground(dark: Boolean): Int {
    val p = getSharedPreferences(PREFS, android.content.Context.MODE_PRIVATE)
    val key = if (dark) GROUND_DARK else GROUND_LIGHT
    return if (p.contains(key)) p.getInt(key, 0) or 0xFF000000.toInt() else if (dark) DARK_GROUND else LIGHT_GROUND
  }

  /** The bars' icons, the window's ground and the web view's for the theme in force: the kept look's ground, and the
   *  icons light over a dark ground whatever the mode (a dark custom look in Light). */
  private fun paintBars() {
    val ground = ground(dark())
    val bars = if (groundIsDark(ground)) SystemBarStyle.dark(Color.TRANSPARENT) else SystemBarStyle.light(Color.TRANSPARENT, Color.TRANSPARENT)
    enableEdgeToEdge(statusBarStyle = bars, navigationBarStyle = bars)
    window.setBackgroundDrawable(ColorDrawable(ground))
    web?.setBackgroundColor(ground)
  }

  /** Round 23 (lane nightstart): the splash of the next start (Android 13 and newer keep it) in the dark or the light
   *  style by the ground it will open on. It can't take any colour, only a style: Next's dark or light ground. Under
   *  Match the system with one light and one dark ground, the app's own style, which follows the system. */
  private fun keepSplash() {
    if (Build.VERSION.SDK_INT < 33) return
    val t = getSharedPreferences(PREFS, android.content.Context.MODE_PRIVATE).getString(THEME, "light")
    val l = groundIsDark(ground(false))
    val d = groundIsDark(ground(true))
    val style = when {
      t == "dark" -> if (d) R.style.Theme_lumen_next_Night else R.style.Theme_lumen_next_Day
      t == "system" && l != d -> android.content.res.Resources.ID_NULL
      t == "system" -> if (d) R.style.Theme_lumen_next_Night else R.style.Theme_lumen_next_Day
      else -> if (l) R.style.Theme_lumen_next_Night else R.style.Theme_lumen_next_Day
    }
    try { splashScreen.setSplashScreenTheme(style) } catch (_: Throwable) {}
  }

  // The system's theme changed with the app open (uiMode is handled here, so the activity is not made again): the
  // page is told, since the web view's own prefers-color-scheme does not follow, and the bars follow under Match the
  // system.
  override fun onConfigurationChanged(newConfig: Configuration) {
    super.onConfigurationChanged(newConfig)
    web?.evaluateJavascript("window.__lumenSystemDark && window.__lumenSystemDark(${systemDark()})", null)
    paintBars()
  }

  // A tapped notice of Lumen Next's (docs/NOTIFY.md): the notification plugin starts this activity with the notice's
  // number (its own NotificationId extra) and what was pressed. Handed to the shell, which knows the number's thread.
  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    noticeTapped(intent)
  }

  private fun noticeTapped(intent: Intent?) {
    // Round 19 (addons-phone): text or a link shared to Lumen from another app (src/share.rs reads it again).
    if (intent != null && (intent.action == Intent.ACTION_SEND || intent.action == Intent.ACTION_SEND_MULTIPLE)) {
      val text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT)?.toString()?.take(65_536) ?: ""
      val subject = intent.getStringExtra(Intent.EXTRA_SUBJECT)?.take(200) ?: ""
      val token = incoming.receive(intent)
      if (text.isNotBlank() || subject.isNotBlank() || token.isNotBlank()) nativeShared(text, subject,token)
      // Taken once: a remade activity (a rotation) doesn't share it again.
      intent.action = Intent.ACTION_MAIN
      return
    }
    // A lumen-community:// link, or the site's pairing address read by the camera (links.rs reads it; nothing is done by
    // a link but opening a place).
    if (intent?.action == Intent.ACTION_VIEW) {
      intent.dataString?.let { if (it.length <= 6144) nativeLink(it) }
      return
    }
    // A notice that is not about one thread names its place; Rust checks it.
    intent?.getStringExtra(PushNotices.EXTRA_PLACE)?.let { nativePlaceTapped(it); return }
    // A notice posted from Rust (PushNotices.kt) names its thread.
    intent?.getStringExtra(PushNotices.EXTRA_THREAD)?.let {
      nativePushTapped(it, intent.getBooleanExtra(PushNotices.EXTRA_REPLY, false))
      return
    }
    if (intent == null || !intent.hasExtra("NotificationId")) return
    nativeNoticeTapped(intent.getIntExtra("NotificationId", 0), intent.getStringExtra("NotificationUserAction") ?: "tap")
  }

  override fun onDestroy() {
    if (current === this) current = null
    speech?.close()
    speech = null
    network?.let { cb -> try { getSystemService(ConnectivityManager::class.java)?.unregisterNetworkCallback(cb) } catch (_: Exception) {} }
    network = null
    if (listening) {
      try { unregisterReceiver(lock) } catch (_: Exception) {}
      listening = false
    }
    super.onDestroy()
  }

  // Edge to edge, the system makes no room for the keyboard by itself (adjustResize does nothing there), so the web
  // view's holder is given the keyboard's height as padding and the page's viewport shrinks as with adjustResize; the
  // keyboard is then taken out of the insets the web view sees, so a WebView that handles it itself (139 and newer)
  // does not count it twice.
  // The bars and the camera cutout: WebView 136 and newer pass them to the page as env(safe-area-inset-*), and the
  // page keeps clear of them. An older WebView reports 0 there, so the web view itself is padded clear of them and
  // the page does not draw under the status bar.
  override fun onWebViewCreate(webView: WebView) {
    web = webView
    incoming.install(webView)
    pictures.install(webView)
    webView.setBackgroundColor(ground(dark()))
    // Round 13 (18): an app, not a web page: no pinch or double-tap zoom of the whole page (the page's viewport says
    // so too). The text still follows the system's font size: textZoom, which the web view takes from it, is left as is.
    webView.settings.setSupportZoom(false)
    webView.settings.builtInZoomControls = false
    webView.settings.displayZoomControls = false
    webView.addOnLayoutChangeListener { _, l, t, r, b, l0, t0, r0, b0 -> if (l != l0 || t != t0 || r != r0 || b != b0) hinge.again() }
    // The page is the app's own (no other page is ever loaded in this web view), and the one thing it may ask
    // Android for here is to save a file the person names.
    webView.addJavascriptInterface(Bridge(), "LumenAndroid")
    // Dictation, reading aloud and calls with a bot, all on the phone.
    speech = Speech(this, webView) { answer ->
      micAnswer = answer
      try { micAsk.launch(Manifest.permission.RECORD_AUDIO) } catch (_: Exception) { micAnswer = null; answer(false) }
    }.also { webView.addJavascriptInterface(it, "LumenSpeech") }
    // Back while the barcode scanner's camera view is open cancels the scan (the plugin has no Back of its own, and
    // Tauri's would close the app). Added after Tauri's, so it is asked first; otherwise it passes Back on.
    onBackPressedDispatcher.addCallback(this, object : OnBackPressedCallback(true) {
      override fun handleOnBackPressed() {
        val parent = webView.parent as? ViewGroup
        // The plugin adds its camera view and overlay beside the web view; nothing else does (class names are
        // shortened in a release build, so they cannot be checked).
        val scanning = parent != null && (0 until parent.childCount).any { parent.getChildAt(it) !== webView }
        if (scanning) {
          webView.evaluateJavascript("window.__lumenCancelScan && window.__lumenCancelScan()", null)
        } else {
          // An overlay or a page can be open even when Chromium has no entry
          // for it. Let the app handle one layer before considering the root.
          webView.evaluateJavascript("window.__lumenBack ? window.__lumenBack() : null") { result ->
            if (isFinishing || isDestroyed || result == "true") return@evaluateJavascript
            if (result == "false" || !webView.canGoBack()) {
              // At the root keep Stay connected and the current activity alive.
              moveTaskToBack(true)
            } else {
              // Before the app mounts (for example during pairing).
              webView.goBack()
            }
          }
        }
      }
    })
    val major = WebView.getCurrentWebViewPackage()?.versionName?.substringBefore('.')?.toIntOrNull() ?: 0
    val padBars = major in 1..135
    val bars = WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
    val ime = WindowInsetsCompat.Type.ime()
    ViewCompat.setOnApplyWindowInsetsListener(webView) { v, insets ->
      val k = insets.getInsets(ime)
      val b = if (padBars) insets.getInsets(bars) else Insets.NONE
      // A WebView draws its page whatever its own padding, so the padding goes on the view that holds it.
      val host = (v.parent as? View) ?: v
      host.updatePadding(left = b.left, top = b.top, right = b.right, bottom = maxOf(k.bottom, b.bottom))
      val seen = WindowInsetsCompat.Builder(insets).setInsets(ime, Insets.NONE)
      if (padBars) seen.setInsets(bars, Insets.NONE)
      ViewCompat.onApplyWindowInsets(v, seen.build())
    }
  }

  private fun deviceName(): String {
    val named = try { Settings.Global.getString(contentResolver, Settings.Global.DEVICE_NAME) } catch (_: Exception) { null }
    return if (!named.isNullOrBlank()) named else "${Build.MANUFACTURER.replaceFirstChar { it.uppercase() }} ${Build.MODEL}"
  }

  companion object {
    @Volatile private var current: MainActivity? = null
    private val gone = ArrayDeque<Long>()

    /**
     * Round 16 (lane android): the page's renderer went (it crashed, or Android ended it for memory). The WebView
     * then says so here (RustWebViewClient.onRenderProcessGone, added by BuildTask.kt); unanswered, Android closes
     * the whole app ("Render process's crash wasn't handled by all associated webviews, triggering application
     * crash"). The note is kept, the dead web view is taken out, and the activity is made again, which makes a new
     * web view for the same page (wry keeps it across a remake). Three times in two minutes and the app closes
     * instead of trying forever.
     */
    @JvmStatic
    fun rendererGone(view: WebView, detail: android.webkit.RenderProcessGoneDetail?): Boolean {
      val a = current
      try { CrashNote.rendererGone(view.context, detail) } catch (_: Throwable) {}
      val now = System.currentTimeMillis()
      synchronized(gone) {
        gone.addLast(now)
        while (gone.isNotEmpty() && now - gone.first() > 120_000) gone.removeFirst()
      }
      try {
        (view.parent as? ViewGroup)?.removeView(view)
        view.destroy()
      } catch (_: Throwable) {}
      if (a == null || a.isFinishing || a.isDestroyed) return true
      if (synchronized(gone) { gone.size } >= 3) a.finishAndRemoveTask() else a.recreate()
      return true
    }

    private const val PREFS = "lumen-shell"
    private const val THEME = "theme"
    // Round 23 (lane nightstart): the kept look's grounds (ARGB), set by the page's setGround.
    private const val GROUND_LIGHT = "groundLight"
    private const val GROUND_DARK = "groundDark"

    /** `#rrggbb` as an opaque colour; null for anything else. */
    @JvmStatic
    fun groundColour(s: String): Int? =
      if (Regex("^#[0-9a-fA-F]{6}$").matches(s)) (s.substring(1).toLong(16).toInt() or 0xFF000000.toInt()) else null

    /** A dark ground (relative luminance under 0.2, as ground.ts says): the bars' icons go light over it. */
    @JvmStatic
    fun groundIsDark(c: Int): Boolean = androidx.core.graphics.ColorUtils.calculateLuminance(c) < 0.2
    /** The dark theme's list ground (src/lib/styles/dark.css), what shows before the page draws. */
    private const val DARK_GROUND = 0xFF181615.toInt()
    // The light theme's list ground (app.css), Warm paper since round 14.
    private const val LIGHT_GROUND = 0xFFF0EEE9.toInt()
  }

  private external fun nativeMainIdle()
  private external fun nativeNetworkChanged()
  private external fun nativeDeviceName(name: String)
  private external fun nativeNoticeTapped(id: Int, action: String)
  private external fun nativePushTapped(thread: String, reply: Boolean)
  private external fun nativePlaceTapped(place: String)
  private external fun nativeLink(link: String)
  private external fun nativeShared(text: String, subject: String, token:String)
  private external fun nativeLocked(locked: Boolean)
}
