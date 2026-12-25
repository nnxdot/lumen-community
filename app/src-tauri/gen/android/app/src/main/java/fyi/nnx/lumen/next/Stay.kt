package fyi.nnx.lumen.next

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.app.job.JobInfo
import android.app.job.JobParameters
import android.app.job.JobScheduler
import android.app.job.JobService
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.net.ConnectivityManager
import android.net.Network
import android.net.Uri
import android.os.Build
import android.os.IBinder
import android.os.PowerManager
import android.provider.Settings
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat
import java.util.Calendar
import org.json.JSONObject

/**
 * The phone's Rust for hearing from the computer with the app closed (src-tauri/src/stay.rs, docs/NOTIFY.md). Loading
 * the library runs none of the app: these work in a process with no activity, page or connection.
 */
object StayNative {
  init {
    System.loadLibrary("lumen_next_lib")
  }

  /** Stay connected's service started: hold a connection to the paired computer. */
  external fun start(dirs: Array<String>)
  /** The service stopped. */
  external fun stop()
  /** The network changed: try now. */
  external fun network()
  /** The check every 15 minutes, with the phone's minute of the day for the quiet hours. Blocks up to 25 s. */
  external fun check(dirs: Array<String>, minute: Int)
  /** The next thing to show, take down or say (JSON). Blocks with no timer until there is one: NoticeLoop only. */
  external fun next(): String?
  /** A notice's key was pressed. Blocks up to 8 s: never on the main thread. */
  external fun act(dirs: Array<String>, asked: String, key: String, reply: String?): String?
  /** There is a pairing to hold. */
  external fun paired(dirs: Array<String>): Boolean
}

/**
 * Stay connected and the check every 15 minutes (PLATFORM-04, CONNECT-45), brought in line at every start, at a reboot,
 * after an update and when the phone is paired or forgotten.
 *
 * Round 15 (Sam: "just make 'Stay Connected' required, Android is agressive with the connection otherwise"): there is
 * no switch. The service runs whenever the phone is paired. The check every 15 minutes stays scheduled as the way in
 * when Android will not start the service (from the background on Android 12 and newer), and does nothing while the
 * service runs. The first time the phone is paired, the page asks for notices and the battery exemption (`setUp`).
 */
object Stay {
  private const val PREFS = "lumen-shell"
  // Round 15: set once the page has asked for notices and the battery exemption, so the questions come once ever.
  private const val ASKED = "staySetUp"
  private const val JOB = 4711
  private const val CHECK_MS = 15 * 60 * 1000L

  /** The pairing to hold, if there is one. */
  fun paired(context: Context): Boolean = try { StayNative.paired(PushNative.dirs(context.applicationContext)) } catch (_: Throwable) { false }

  fun asked(context: Context) = context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(ASKED, false)

  fun markAsked(context: Context) {
    context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean(ASKED, true).apply()
  }

  /** The service while paired, with the check every 15 minutes beside it for when Android refuses the service. */
  fun sync(context: Context) {
    val app = context.applicationContext
    val paired = paired(app)
    val service = Intent(app, StayService::class.java)
    if (paired) {
      // Refused from the background on some paths (Android 12 and newer); it starts with the app next time, and the
      // check covers the time between. Round 16: only when it isn't running already (this runs at every resume).
      if (!StayService.running) try { ContextCompat.startForegroundService(app, service) } catch (_: Exception) {}
    } else {
      app.stopService(service)
    }
    val js = app.getSystemService(JobScheduler::class.java) ?: return
    if (paired) {
      if (js.allPendingJobs.none { it.id == JOB }) {
        val job = JobInfo.Builder(JOB, ComponentName(app, StayCheck::class.java))
          .setPeriodic(CHECK_MS)
          .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
          .setPersisted(true)
          .build()
        try { js.schedule(job) } catch (_: Exception) {}
      }
    } else {
      js.cancel(JOB)
    }
  }

  /** Battery use is Unrestricted for Lumen Next (Android may otherwise hold the connection back while the phone sleeps). */
  fun unrestricted(context: Context): Boolean = try {
    context.getSystemService(PowerManager::class.java)?.isIgnoringBatteryOptimizations(context.packageName) == true
  } catch (_: Exception) { false }

  /** Android's own question to let Lumen Next run unrestricted, then the app's own settings page if there is none. */
  fun batteryAsks(context: Context): List<Intent> = listOf(
    Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${context.packageName}")),
    Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:${context.packageName}")),
  )

  /** Ask again (the page's key): Android's own question, else the app's own settings page. */
  fun openBattery(context: Context) {
    for (i in batteryAsks(context)) {
      try {
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(i)
        return
      } catch (_: Exception) {}
    }
  }

  /** Android's page of Lumen Next's notices, where she turns them on once Android no longer asks. */
  fun openNotices(context: Context) {
    val page = Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, context.packageName)
    for (i in listOf(page, batteryAsks(context)[1])) {
      try {
        i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        context.startActivity(i)
        return
      } catch (_: Exception) {}
    }
  }

  /** What the page shows of it (`Shell.stay`): JSON. */
  fun state(context: Context): String = JSONObject()
    .put("paired", paired(context))
    .put("asked", asked(context))
    .put("running", StayService.running)
    .put("unrestricted", unrestricted(context))
    .put("notices", NotificationManagerCompat.from(context).areNotificationsEnabled())
    .toString()
}

/** Stay connected: the connection is held with Lumen Next closed, under one quiet notice. */
class StayService : Service() {
  private val network = object : ConnectivityManager.NetworkCallback() {
    private var current: Network? = null
    // Only another network: the one in use is "available" again whenever other connections come and go.
    override fun onAvailable(n: Network) {
      if (n == current) return
      current = n
      try { StayNative.network() } catch (_: Throwable) {}
    }
    override fun onLost(n: Network) {
      if (n == current) current = null
    }
  }

  /** Doze lets the network go without saying it came back: when the phone leaves it, try now. */
  private val doze = object : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
      if (getSystemService(PowerManager::class.java)?.isDeviceIdleMode == false) try { StayNative.network() } catch (_: Throwable) {}
    }
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    CrashNote.install(this)
    NoticeLoop.ensure(this)
    channel(this)
    val started = foreground()
    if (!started) {
      stopSelf()
      return
    }
    running = true
    me = this
    try { getSystemService(ConnectivityManager::class.java)?.registerDefaultNetworkCallback(network) } catch (_: Exception) {}
    try {
      ContextCompat.registerReceiver(this, doze, IntentFilter(PowerManager.ACTION_DEVICE_IDLE_MODE_CHANGED), ContextCompat.RECEIVER_NOT_EXPORTED)
    } catch (_: Exception) {}
  }

  /** Under its notice. Round 16: also at every start, so each startForegroundService is answered (Android ends an
   *  app whose service doesn't, "did not then call Service.startForeground()"). */
  private fun foreground(): Boolean = try {
    val type = if (Build.VERSION.SDK_INT >= 34) ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE else 0
    ServiceCompat.startForeground(this, NOTICE, notice(this, line ?: "", title ?: ""), type)
    true
  } catch (_: Exception) { false }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    if (!running) return START_NOT_STICKY
    foreground()
    val dirs = PushNative.dirs(applicationContext)
    val paired = try { StayNative.paired(dirs) } catch (_: Throwable) { false }
    if (!paired) {
      stopSelf()
      return START_NOT_STICKY
    }
    Thread({ try { StayNative.start(dirs) } catch (_: Throwable) {} }, "lumen-stay").start()
    return START_STICKY
  }

  override fun onDestroy() {
    running = false
    me = null
    try { StayNative.stop() } catch (_: Throwable) {}
    try { getSystemService(ConnectivityManager::class.java)?.unregisterNetworkCallback(network) } catch (_: Exception) {}
    try { unregisterReceiver(doze) } catch (_: Exception) {}
    super.onDestroy()
  }

  companion object {
    private const val NOTICE = 7
    private const val CHANNEL = "lumen-stay"
    @Volatile var running = false
      private set
    @Volatile private var me: StayService? = null
    @Volatile private var line: String? = null
    @Volatile private var title: String? = null
    @Volatile private var channelName: String = "Staying connected"
    @Volatile private var channelText: String = ""

    /** How the connection stands, from Rust (`{"stay": …}`): the quiet notice's one line. */
    fun said(o: JSONObject) {
      title = o.text("title")
      line = o.text("line")
      channelName = o.text("channel", channelName)
      channelText = o.text("channelText", channelText)
      val s = me ?: return
      try { NotificationManagerCompat.from(s).notify(NOTICE, notice(s, line ?: "", title ?: "")) } catch (_: SecurityException) {}
    }

    private fun channel(context: Context) {
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
      val nm = context.getSystemService(NotificationManager::class.java) ?: return
      // The lowest importance: no sound, no peek, folded away in the shade.
      val ch = NotificationChannel(CHANNEL, channelName, NotificationManager.IMPORTANCE_MIN)
      ch.description = channelText
      ch.setShowBadge(false)
      nm.createNotificationChannel(ch)
    }

    private fun notice(context: Context, text: String, head: String): Notification {
      val open = Intent(context, MainActivity::class.java).apply { flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP }
      return NotificationCompat.Builder(context, CHANNEL)
        .setSmallIcon(R.drawable.ic_stat_lumen)
        .setContentTitle(head.ifEmpty { channelName })
        .setContentText(text)
        .setOngoing(true)
        .setSilent(true)
        .setShowWhen(false)
        .setPriority(NotificationCompat.PRIORITY_MIN)
        .setCategory(NotificationCompat.CATEGORY_SERVICE)
        // The computer's name is all it says; a locked screen shows the same.
        .setVisibility(NotificationCompat.VISIBILITY_PUBLIC)
        .setForegroundServiceBehavior(NotificationCompat.FOREGROUND_SERVICE_DEFERRED)
        .setContentIntent(PendingIntent.getActivity(context, 7, open, PendingIntent.FLAG_IMMUTABLE))
        .build()
    }
  }
}

/** Android forgets the service and the job's place after a reboot and an update: put them back. */
class StayBoot : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    CrashNote.install(context)
    when (intent.action) {
      Intent.ACTION_BOOT_COMPLETED, Intent.ACTION_MY_PACKAGE_REPLACED -> Stay.sync(context)
    }
  }
}

/**
 * The check every 15 minutes, for when the service is not running (Android would not start it from the background):
 * one connection, what needs her since, and closed. While the service runs it does nothing.
 */
class StayCheck : JobService() {
  override fun onStartJob(params: JobParameters): Boolean {
    if (StayService.running) return false
    val app = applicationContext
    CrashNote.install(app)
    NoticeLoop.ensure(app)
    Thread {
      try {
        val c = Calendar.getInstance()
        StayNative.check(PushNative.dirs(app), c.get(Calendar.HOUR_OF_DAY) * 60 + c.get(Calendar.MINUTE))
      } catch (_: Throwable) {
      } finally {
        jobFinished(params, false)
      }
    }.start()
    return true
  }

  override fun onStopJob(params: JobParameters): Boolean = false
}
