package fyi.nnx.lumen.next

import android.app.KeyguardManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.graphics.Paint
import android.graphics.Typeface
import android.os.Build
import android.text.TextPaint
import android.util.TypedValue
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import androidx.core.app.RemoteInput
import androidx.core.content.ContextCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.ProcessLifecycleOwner
import org.json.JSONArray
import org.json.JSONObject

/**
 * Posts and takes down Lumen Next's notices on Android (docs/NOTIFY.md, docs/PUSH.md): a push's, Stay connected's and
 * the check's, and the app's own while it runs in the background. Every word comes from Rust (stay.rs
 * `notice_json`), worded as the in-app notice is; so do the keys (answer.rs), which run in PushActionReceiver.
 */
object PushNotices {
  const val EXTRA_THREAD = "LumenPushThread"
  const val EXTRA_PLACE = "LumenPlace"
  const val EXTRA_REPLY = "LumenReply"
  const val REPLY_KEY = "reply"
  private const val CHANNEL_ID = "lumen-push"

  /** Acts on one thing Rust gave: a notice to show, one to take down, or Stay connected's line. */
  fun handle(context: Context, json: String?) {
    if (json == null) return
    val o = try { JSONObject(json) } catch (_: Exception) { return }
    o.optJSONObject("stay")?.let { StayService.said(it); return }
    // Round 23 (docs/LIVE.md): the live card, shown in front too (the status bar's chip and the lock screen).
    o.optJSONObject("live")?.let { LiveCard.handle(context, it); return }
    o.optJSONObject("cancel")?.let { c ->
      cancel(context, c.text("tag"), c.optInt("id"))
      return
    }
    val s = o.optJSONObject("show") ?: return
    // In front, the app shows what needs you itself.
    if (inFront()) return
    val nm = NotificationManagerCompat.from(context)
    if (!nm.areNotificationsEnabled()) return
    // Round 19 (addons-phone): an add-on's own notice has a channel of its own ("From add-ons").
    val chId = s.text("channelId").ifEmpty { CHANNEL_ID }
    channel(context, chId, s.text("channel"), s.text("channelText"))
    val id = s.optInt("id")
    val tag = s.text("tag")
    val thread = s.text("thread")
    val place = s.text("place")
    val tap = PendingIntent.getActivity(context, id, openIntent(context, thread, place, false), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    // A locked screen shows no thread's title and no command (docs/NOTIFY.md): the notice is private, with a public
    // version in generic words; posted while the phone is locked, the notice itself carries them, its detail put in
    // its place once the phone is unlocked.
    val publicTitle = s.text("publicTitle")
    val publicBody = s.text("publicBody")
    val locked = locked(context)
    val lockedVersion = NotificationCompat.Builder(context, chId)
      .setSmallIcon(R.drawable.ic_stat_lumen)
      .setContentTitle(publicTitle)
      .setContentText(publicBody)
      .setContentIntent(tap)
      .setAutoCancel(true)
      .build()
    // Allow only where the line it allows is shown whole on this phone at its text size: the collapsed notice's text
    // is then that line alone (its keys show there too).
    val allowLine = s.text("allowLine")
    val allows = allowLine.isNotEmpty() && fitsOneLine(context, allowLine)
    val keys = s.optJSONArray(if (allows) "keys" else "keysNoAllow") ?: JSONArray()
    fun detailed(shown: Boolean): NotificationCompat.Builder {
      val title = if (shown) s.text("title") else publicTitle
      val body = if (shown) s.text("body") else publicBody
      val short = if (shown && allows) allowLine else body.substringBefore('\n')
      return NotificationCompat.Builder(context, chId)
        .setSmallIcon(R.drawable.ic_stat_lumen)
        .setContentTitle(title)
        .setContentText(short)
        .setStyle(NotificationCompat.BigTextStyle().bigText(body))
        .setSubText(if (shown) s.text("machine") else null)
        .setContentIntent(tap)
        .setAutoCancel(true)
        .setOnlyAlertOnce(true)
        .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
        .setPublicVersion(lockedVersion)
        .setCategory(NotificationCompat.CATEGORY_MESSAGE)
        .setPriority(if (chId == CHANNEL_ID) NotificationCompat.PRIORITY_HIGH else NotificationCompat.PRIORITY_DEFAULT)
    }
    val b = detailed(!locked)
    val later = if (locked) detailed(true) else null
    for (i in 0 until minOf(keys.length(), 3)) {
      val k = keys.optJSONObject(i) ?: continue
      val action = key(context, s, k, id, tag, thread) ?: continue
      b.addAction(action)
      later?.addAction(action)
    }
    try { nm.notify(tag, id, b.build()) } catch (_: SecurityException) {}
    if (later != null) Unlocked.later(context, tag, id, later.build())
  }

  /** One key: Open starts the app on its thread; the others go to PushActionReceiver, after the phone is unlocked. */
  private fun key(context: Context, s: JSONObject, k: JSONObject, id: Int, tag: String, thread: String): NotificationCompat.Action? {
    val kid = k.text("id")
    val title = k.text("title")
    if (kid.isEmpty() || title.isEmpty()) return null
    val code = id * 8 + (kid.hashCode() and 7)
    if (kid == "open") {
      val pi = PendingIntent.getActivity(context, code, openIntent(context, thread, "", false), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
      return NotificationCompat.Action.Builder(0, title, pi).build()
    }
    val i = Intent(context, PushActionReceiver::class.java).apply {
      // Its own action, so two keys of one notice never share an intent.
      action = "fyi.nnx.lumen.next.key.$kid"
      putExtra("id", id)
      putExtra("tag", tag)
      putExtra("key", kid)
      // Round 19 (addons-phone): an add-on's key carries what it acts on itself.
      putExtra("asked", k.text("asked").ifEmpty { s.text("asked") })
      putExtra("title", s.text("title"))
      putExtra("publicTitle", s.text("publicTitle"))
      putExtra("publicBody", s.text("publicBody"))
      putExtra("thread", thread)
      putExtra("openToAnswer", s.text("openToAnswer"))
    }
    val reply = k.optBoolean("reply")
    // Typed words come back in the intent, so Reply's must be mutable (Android 12 and newer).
    val flags = PendingIntent.FLAG_UPDATE_CURRENT or
      if (reply && Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else PendingIntent.FLAG_IMMUTABLE
    val pi = PendingIntent.getBroadcast(context, code, i, flags)
    val a = NotificationCompat.Action.Builder(0, title, pi)
      // Nothing is answered from a locked phone: Android asks to unlock first.
      .setAuthenticationRequired(true)
    if (reply) {
      a.addRemoteInput(RemoteInput.Builder(REPLY_KEY).setLabel(s.text("replyHint")).build())
      a.setAllowGeneratedReplies(false)
    }
    return a.build()
  }

  fun openIntent(context: Context, thread: String?, place: String?, reply: Boolean) = Intent(context, MainActivity::class.java).apply {
    flags = Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP
    if (!place.isNullOrEmpty()) putExtra(EXTRA_PLACE, place) else putExtra(EXTRA_THREAD, thread ?: "")
    if (reply) putExtra(EXTRA_REPLY, true)
  }

  /**
   * The old Lumen's rule (ApproveFits.AndroidNotification): the collapsed notice's one line, 14 sp in a 360 dp phone's
   * narrowest line (216 dp on the 2025 template), at the font scale chosen now; fewer than 12 characters certain there
   * and no Allow at all.
   */
  private fun fitsOneLine(context: Context, text: String): Boolean {
    val c = context.resources.configuration
    val widthDp = minOf(c.screenWidthDp, 360) - 144
    if (widthDp <= 0) return false
    val scale = maxOf(c.fontScale, 1f)
    val limit = (15 * 2.0f / scale * minOf(widthDp / 216f, 1f)).toInt()
    // Both: no more characters than are certain at this size (none at all under 12), and its own measure.
    if (limit < 12 || text.length > limit) return false
    val m = context.resources.displayMetrics
    val paint = TextPaint(Paint.ANTI_ALIAS_FLAG).apply {
      textSize = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, 14f, m)
      typeface = Typeface.DEFAULT
    }
    return paint.measureText(text) <= widthDp * m.density
  }

  /** Cancels a notice and forgets its detail. */
  fun cancel(context: Context, tag: String?, id: Int) {
    NotificationManagerCompat.from(context).cancel(tag, id)
    Unlocked.forget(tag, id)
  }

  fun locked(context: Context): Boolean = try {
    context.getSystemService(KeyguardManager::class.java)?.isKeyguardLocked == true
  } catch (_: Exception) { false }

  private fun channel(context: Context, id: String, name: String, text: String) {
    if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return
    val nm = context.getSystemService(NotificationManager::class.java) ?: return
    // An add-on's notices never pop over the screen as an agent's request does.
    val importance = if (id == CHANNEL_ID) NotificationManager.IMPORTANCE_HIGH else NotificationManager.IMPORTANCE_DEFAULT
    val ch = NotificationChannel(id, name.ifEmpty { "From your computers" }, importance)
    ch.description = text
    nm.createNotificationChannel(ch)
  }

  private fun inFront(): Boolean = try {
    ProcessLifecycleOwner.get().lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
  } catch (_: Exception) { false }
}

/**
 * Hands what Rust says (StayNative.next) to PushNotices, on a thread of its own that waits with no timer. One per
 * process, started by the activity, Stay connected's service and the check, whichever comes first.
 */
object NoticeLoop {
  @Volatile private var started = false

  @Synchronized
  fun ensure(context: Context) {
    if (started) return
    started = true
    val app = context.applicationContext
    val t = Thread {
      while (true) {
        // Round 16: a failed call (the library missing, say) waits a little instead of spinning a core forever.
        val s = try { StayNative.next() } catch (_: Throwable) { try { Thread.sleep(5_000) } catch (_: InterruptedException) {}; null } ?: continue
        try { PushNotices.handle(app, s) } catch (_: Exception) {}
      }
    }
    t.isDaemon = true
    t.name = "lumen-notices"
    t.start()
  }
}

/**
 * The detail of notices posted while the phone was locked, put in their place (without a sound) once it is unlocked,
 * while this process lives. One the person cleared meanwhile is not brought back; if the process has gone, the notice
 * keeps its generic words and a tap opens its thread.
 */
object Unlocked {
  private val waiting = HashMap<String, Triple<String?, Int, Notification>>()
  private var listening = false

  @Synchronized
  fun later(context: Context, tag: String?, id: Int, n: Notification) {
    waiting["$tag/$id"] = Triple(tag, id, n)
    if (listening) return
    val app = context.applicationContext
    val r = object : BroadcastReceiver() {
      override fun onReceive(c: Context, intent: Intent) {
        if (intent.action == Intent.ACTION_USER_PRESENT) show(app)
      }
    }
    try {
      ContextCompat.registerReceiver(app, r, IntentFilter(Intent.ACTION_USER_PRESENT), ContextCompat.RECEIVER_NOT_EXPORTED)
      listening = true
    } catch (_: Exception) {}
  }

  @Synchronized
  fun forget(tag: String?, id: Int) {
    waiting.remove("$tag/$id")
  }

  @Synchronized
  private fun show(context: Context) {
    val nm = context.getSystemService(NotificationManager::class.java) ?: return
    val active = try { nm.activeNotifications.map { "${it.tag}/${it.id}" }.toSet() } catch (_: Exception) { emptySet() }
    for ((key, w) in waiting) {
      if (key in active) {
        try { nm.notify(w.first, w.second, w.third) } catch (_: SecurityException) {}
      }
    }
    waiting.clear()
  }
}

/**
 * A notice's key (Allow once, Deny, Reply, a choice, Stop, Mark done): answered without opening the app, through a
 * connection that is up or one made for it, in the background and within 8 s. Done: the notice goes. Not taken: the
 * notice stays and says why, and a tap opens the thread.
 */
class PushActionReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    CrashNote.install(context)
    val done = goAsync()
    val app = context.applicationContext
    Thread {
      try {
        val id = intent.getIntExtra("id", 0)
        val tag = intent.getStringExtra("tag")
        val thread = intent.getStringExtra("thread")
        val key = intent.getStringExtra("key") ?: ""
        val reply = RemoteInput.getResultsFromIntent(intent)?.getCharSequence(PushNotices.REPLY_KEY)?.toString()
        val r = try { StayNative.act(PushNative.dirs(app), intent.getStringExtra("asked") ?: "", key, reply) } catch (_: Throwable) { null }
        val o = try { JSONObject(r ?: "") } catch (_: Exception) { JSONObject() }
        when (o.text("outcome")) {
          "done" -> PushNotices.cancel(app, tag, id)
          "open" -> {
            PushNotices.cancel(app, tag, id)
            try { app.startActivity(PushNotices.openIntent(app, thread, "", key == "reply")) } catch (_: Exception) {}
          }
          else -> say(app, intent, id, tag, thread, o.text("words", intent.getStringExtra("openToAnswer") ?: ""))
        }
      } finally {
        done.finish()
      }
    }.start()
  }

  /** The notice in place, with what happened, and a tap that opens the thread. Private, as the one it replaces. */
  private fun say(app: Context, intent: Intent, id: Int, tag: String?, thread: String?, words: String) {
    Unlocked.forget(tag, id)
    val tap = PendingIntent.getActivity(app, id, PushNotices.openIntent(app, thread, "", false), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    val lockedVersion = NotificationCompat.Builder(app, "lumen-push")
      .setSmallIcon(R.drawable.ic_stat_lumen)
      .setContentTitle(intent.getStringExtra("publicTitle"))
      .setContentText(intent.getStringExtra("publicBody"))
      .setContentIntent(tap)
      .setAutoCancel(true)
      .build()
    val title = if (PushNotices.locked(app)) intent.getStringExtra("publicTitle") else intent.getStringExtra("title")
    val n = NotificationCompat.Builder(app, "lumen-push")
      .setSmallIcon(R.drawable.ic_stat_lumen)
      .setContentTitle(title)
      .setContentText(words)
      .setStyle(NotificationCompat.BigTextStyle().bigText(words))
      .setContentIntent(tap)
      .setAutoCancel(true)
      .setOnlyAlertOnce(true)
      .setVisibility(NotificationCompat.VISIBILITY_PRIVATE)
      .setPublicVersion(lockedVersion)
      .build()
    try { NotificationManagerCompat.from(app).notify(tag, id, n) } catch (_: SecurityException) {}
  }
}
