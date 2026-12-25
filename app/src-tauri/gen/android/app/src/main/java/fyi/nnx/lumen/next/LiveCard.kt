package fyi.nnx.lumen.next

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RectF
import android.graphics.Typeface
import android.graphics.drawable.Icon
import android.os.Build
import android.os.Bundle
import org.json.JSONObject

/**
 * Live cards (docs/LIVE.md, round 23): what agents on her computers are doing, as one notification Android 16 promotes
 * to a Live Update (the status bar's chip, the top of the shade, the lock screen). Every word comes from Rust
 * (`live_card.rs`, `{"live": …}` through the notices' queue or a push).
 *
 * - **Android 16 (API 36) and newer:** an ongoing notification that asks to be promoted
 *   (`Notification.EXTRA_REQUEST_PROMOTED_ONGOING`, with `POST_PROMOTED_NOTIFICATIONS` in the manifest, a normal
 *   permission). Promotion needs: ongoing, a title, a standard / BigText / Progress style, no custom views, not a group
 *   summary, not colorized, a channel above IMPORTANCE_MIN. One thread: `Notification.ProgressStyle`, its plan as
 *   segments with the agent's mark as the tracker (no plan: an indeterminate bar). Several: BigTextStyle, a line each.
 *   The chip shows the chronometer (the turn's time, counted by the phone) or `setShortCriticalText` ("Asks", a count).
 * - **Older Android:** the same ongoing notification with a determinate bar (`setProgress`).
 * - **Finished:** not ongoing (a past activity is no Live Update), and it times out by itself a minute after the end.
 * - **Dismissed by her:** not posted again until what it shows changes (Google's rule: don't repost a dismissed one).
 */
object LiveCard {
  private const val CHANNEL_ID = "lumen-live"
  private const val PREFS = "lumen-live"
  private const val DISMISSED = "dismissed"

  // Matches the Rust process lifetime. Socket notices and push deliveries use different threads.
  private var lastRevision = 0L

  @Synchronized
  fun handle(context: Context, o: JSONObject) {
    val revision = o.optLong("revision")
    if (revision > 0) {
      if (revision <= lastRevision) return
      lastRevision = revision
    }
    val nm = context.getSystemService(NotificationManager::class.java) ?: return
    val tag = o.optString("tag", "lumen-live")
    val id = o.optInt("id")
    if (!o.optBoolean("show")) {
      nm.cancel(tag, id)
      forgetDismissed(context)
      return
    }
    if (!nm.areNotificationsEnabled()) return
    val key = signature(o)
    if (key == context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(DISMISSED, null)) return
    channel(context, nm, o.optString("channel"), o.optString("channelText"))
    try { nm.notify(tag, id, build(context, o, key)) } catch (_: SecurityException) {}
  }

  /** What the card shows, as a key: a dismissed card stays away until this changes. */
  private fun signature(o: JSONObject): String {
    val lines = o.optJSONArray("lines")
    val parts = mutableListOf<String>()
    if (lines == null) parts.add("${o.optString("thread")}:${o.optString("text").substringBefore(" · ")}:${o.optBoolean("finished")}")
    else for (i in 0 until lines.length()) lines.optJSONObject(i)?.let { parts.add("${it.optString("thread")}:${it.optString("state")}") }
    return parts.joinToString("|")
  }

  fun build(context: Context, o: JSONObject, key: String): Notification {
    val finished = o.optBoolean("finished")
    val asks = o.optBoolean("asks")
    val project = o.optJSONObject("project") ?: JSONObject()
    val tint = projectColor(context, project.optString("color"))
    val thread = o.optString("thread")
    val tap = PendingIntent.getActivity(context, 0x4c49, PushNotices.openIntent(context, thread, "", false),
      PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    val b = Notification.Builder(context, CHANNEL_ID)
      .setSmallIcon(chipIcon(project.optString("initial", "L")))
      .setLargeIcon(tile(project.optString("initial", "L"), tint))
      .setContentTitle(o.optString("title"))
      .setContentText(o.optString("text").substringBefore('\n'))
      .setSubText(o.optString("sub").ifEmpty { null })
      .setContentIntent(tap)
      .setOnlyAlertOnce(true)
      .setCategory(if (asks) Notification.CATEGORY_REMINDER else Notification.CATEGORY_PROGRESS)
      .setOngoing(!finished)
      .setAutoCancel(finished)
      .setDeleteIntent(dismissed(context, key))
    if (asks) b.setColor(context.getColor(R.color.live_asks))
    val now = System.currentTimeMillis()
    val whenAt = o.optLong("when", now)
    b.setWhen(whenAt).setShowWhen(true).setUsesChronometer(o.optBoolean("chrono"))
    if (o.has("timeoutAt")) b.setTimeoutAfter(maxOf(1_000L, o.optLong("timeoutAt") - now))
    val segments = o.optInt("segments")
    val done = o.optInt("done")
    val single = o.optJSONArray("lines") == null
    if (Build.VERSION.SDK_INT >= 36) {
      o.optString("chip").takeIf { it.isNotEmpty() && it != "null" }?.let { b.setShortCriticalText(it) }
      if (!finished) b.addExtras(Bundle().apply { putBoolean(Notification.EXTRA_REQUEST_PROMOTED_ONGOING, true) })
      if (single && !asks && !finished) b.setStyle(progress(context, o.optString("agentId"), segments, done))
      else b.setStyle(Notification.BigTextStyle().bigText(o.optString("text")))
    } else {
      if (single && !asks && !finished) b.setProgress(maxOf(segments, 0), done, segments == 0)
      b.setStyle(Notification.BigTextStyle().bigText(o.optString("text")))
    }
    val keys = o.optJSONArray("keys")
    if (keys != null) for (i in 0 until minOf(keys.length(), 2)) {
      val k = keys.optJSONObject(i) ?: continue
      action(context, o, k)?.let { b.addAction(it) }
    }
    // What a locked screen shows: everything, the project and the time, or nothing.
    when (o.optString("lock")) {
      "all" -> b.setVisibility(Notification.VISIBILITY_PUBLIC)
      "none" -> b.setVisibility(Notification.VISIBILITY_SECRET)
      else -> {
        b.setVisibility(Notification.VISIBILITY_PRIVATE)
        val pub = Notification.Builder(context, CHANNEL_ID)
          .setSmallIcon(chipIcon(project.optString("initial", "L")))
          .setContentTitle(o.optString("publicTitle"))
          .setContentText(o.optString("publicText"))
          .setWhen(whenAt).setShowWhen(true).setUsesChronometer(o.optBoolean("chrono"))
          .setOngoing(!finished)
        if (asks) pub.setColor(context.getColor(R.color.live_asks))
        if (Build.VERSION.SDK_INT >= 36) {
          o.optString("chip").takeIf { it.isNotEmpty() && it != "null" }?.let { pub.setShortCriticalText(it) }
          if (!finished) pub.addExtras(Bundle().apply { putBoolean(Notification.EXTRA_REQUEST_PROMOTED_ONGOING, true) })
        }
        b.setPublicVersion(pub.build())
      }
    }
    return b.build()
  }

  /** The turn as segments (its plan's rows), filled to the row it is on, with the agent's mark riding that point. */
  private fun progress(context: Context, agentId: String, segments: Int, done: Int): Notification.Style {
    val s = Notification.ProgressStyle()
    if (segments <= 0) return s.setProgressIndeterminate(true)
    s.setProgressSegments((0 until segments).map { Notification.ProgressStyle.Segment(1) })
    s.setProgress(done.coerceIn(0, segments))
    s.setProgressTrackerIcon(Icon.createWithResource(context, agentMark(agentId)))
    return s
  }

  private fun agentMark(agentId: String): Int = when {
    agentId.startsWith("claude") -> R.drawable.ic_agent_claude
    agentId.startsWith("codex") -> R.drawable.ic_agent_codex
    agentId.startsWith("opencode") -> R.drawable.ic_agent_opencode
    else -> R.drawable.ic_stat_lumen
  }

  private fun action(context: Context, o: JSONObject, k: JSONObject): Notification.Action? {
    val kid = k.optString("id")
    val title = k.optString("title")
    if (kid.isEmpty() || title.isEmpty()) return null
    val thread = o.optString("thread")
    val pi = if (kid == "open") {
      PendingIntent.getActivity(context, 0x4c4a, PushNotices.openIntent(context, thread, "", false),
        PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    } else {
      val i = Intent(context, PushActionReceiver::class.java).apply {
        action = "fyi.nnx.lumen.next.live.$kid"
        putExtra("id", o.optInt("id"))
        putExtra("tag", o.optString("tag"))
        putExtra("key", kid)
        putExtra("asked", k.optString("asked"))
        putExtra("title", o.optString("title"))
        putExtra("publicTitle", o.optString("publicTitle"))
        putExtra("publicBody", o.optString("publicText"))
        putExtra("thread", thread)
      }
      PendingIntent.getBroadcast(context, 0x4c4b, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    }
    val a = Notification.Action.Builder(null as Icon?, title, pi)
    // Stop is never pressed from a locked phone: Android asks to unlock first.
    if (kid != "open" && Build.VERSION.SDK_INT >= 31) a.setAuthenticationRequired(true)
    return a.build()
  }

  private fun dismissed(context: Context, key: String): PendingIntent {
    val i = Intent(context, LiveDismissed::class.java).apply { putExtra("key", key) }
    return PendingIntent.getBroadcast(context, 0x4c4c, i, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
  }

  fun markDismissed(context: Context, key: String?) {
    context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putString(DISMISSED, key).apply()
  }

  private fun forgetDismissed(context: Context) {
    context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().remove(DISMISSED).apply()
  }

  /** The project's colour as it keeps it (`#rrggbb`), else Lumen's teal. */
  private fun projectColor(context: Context, c: String): Int =
    try { if (c.startsWith("#")) Color.parseColor(c) else context.getColor(R.color.live_project) } catch (_: Exception) { context.getColor(R.color.live_project) }

  /** The status bar's icon: the project's initial cut out of a square (a status bar icon is a mask). */
  private fun chipIcon(initial: String): Icon {
    val n = 96
    val bm = Bitmap.createBitmap(n, n, Bitmap.Config.ARGB_8888)
    val c = Canvas(bm)
    val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = Color.WHITE }
    c.drawRoundRect(RectF(6f, 6f, n - 6f, n - 6f), 18f, 18f, p)
    p.xfermode = PorterDuffXfermode(PorterDuff.Mode.CLEAR)
    letter(c, p, initial, n)
    return Icon.createWithBitmap(bm)
  }

  /** The card's large icon: the project's tile in its colour with its initial. */
  private fun tile(initial: String, tint: Int): Icon {
    val n = 128
    val bm = Bitmap.createBitmap(n, n, Bitmap.Config.ARGB_8888)
    val c = Canvas(bm)
    val p = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = tint }
    c.drawRoundRect(RectF(0f, 0f, n.toFloat(), n.toFloat()), 28f, 28f, p)
    p.color = Color.WHITE
    letter(c, p, initial, n)
    return Icon.createWithBitmap(bm)
  }

  private fun letter(c: Canvas, p: Paint, initial: String, n: Int) {
    p.textSize = n * 0.56f
    p.typeface = Typeface.create(Typeface.DEFAULT, Typeface.BOLD)
    p.textAlign = Paint.Align.CENTER
    val y = n / 2f - (p.descent() + p.ascent()) / 2f
    c.drawText(initial.take(1), n / 2f, y, p)
  }

  private fun channel(context: Context, nm: NotificationManager, name: String, text: String) {
    // Above IMPORTANCE_MIN (Android promotes nothing from a MIN channel), and quiet: a card that changes every few
    // seconds never makes a sound (each post is setOnlyAlertOnce too).
    val ch = NotificationChannel(CHANNEL_ID, name.ifEmpty { "Live cards" }, NotificationManager.IMPORTANCE_LOW)
    ch.description = text
    ch.setShowBadge(false)
    ch.lockscreenVisibility = Notification.VISIBILITY_PRIVATE
    nm.createNotificationChannel(ch)
  }

  /** Whether Android lets Lumen's cards be promoted (her switch in the system's settings), and where to turn it on. */
  fun promotable(context: Context): Boolean =
    if (Build.VERSION.SDK_INT >= 36) {
      try { context.getSystemService(NotificationManager::class.java)?.canPostPromotedNotifications() == true } catch (_: Exception) { false }
    } else false
}

/** She swiped the card away: it stays away until what it shows changes. */
class LiveDismissed : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    LiveCard.markDismissed(context, intent.getStringExtra("key"))
  }
}
