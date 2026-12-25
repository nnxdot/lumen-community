package fyi.nnx.lumen.next

import android.app.PendingIntent
import android.appwidget.AppWidgetManager
import android.appwidget.AppWidgetProvider
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.widget.RemoteViews
import org.json.JSONObject

// Only aggregate counters and four RGB values are retained. Quick actions always open the app for review.
class HomeWidget : AppWidgetProvider() {
  override fun onUpdate(context: Context, manager: AppWidgetManager, ids: IntArray) {
    render(context, manager, ids)
  }
  companion object {
    private const val STORE = "lumen.widget"
    fun update(context: Context, data: JSONObject) {
      val manager = AppWidgetManager.getInstance(context)
      val ids = manager.getAppWidgetIds(ComponentName(context, HomeWidget::class.java))
      if (ids.isEmpty()) return
      val store = context.getSharedPreferences(STORE, Context.MODE_PRIVATE).edit()
      val colors = data.optJSONArray("palette")
      val palette = if (colors?.length() == 4) IntArray(4) { colors.optInt(it, -1) } else null
      val valid = palette != null && palette.all { it in 0..0xffffff }
      store.putBoolean("themed", valid)
      for (i in 0..3) {
        if (valid) store.putInt("color$i", palette!![i] or android.graphics.Color.BLACK)
        else store.remove("color$i")
      }
      store.putInt("running",data.optInt("running", -1))
        .putInt("asks", data.optInt("asks", -1))
        .putInt("quota", data.optInt("quota", -1))
        .putLong("at",System.currentTimeMillis()).apply()
      render(context,manager,ids)
    }
    private fun render(c:Context, manager:AppWidgetManager, ids:IntArray) {
      val state = c.getSharedPreferences(STORE,Context.MODE_PRIVATE)
      val views = RemoteViews(c.packageName,R.layout.lumen_activity)
      fun color(index: Int, fallback: Int): Int =
        if (state.getBoolean("themed", false)) state.getInt("color$index", c.getColor(fallback))
        else c.getColor(fallback)
      views.setInt(R.id.widget_backdrop, "setColorFilter", color(0, R.color.widget_surface))
      views.setTextColor(R.id.widget_activity, color(1, R.color.widget_text))
      views.setTextColor(R.id.widget_title, color(2, R.color.widget_secondary))
      views.setTextColor(R.id.widget_quota, color(2, R.color.widget_secondary))
      views.setTextColor(R.id.widget_new, color(3, R.color.widget_link))
      val running = state.getInt("running",-1)
      val quota = state.getInt("quota",-1)
      val updated = state.getLong("at",0L)
      val time = android.text.format.DateUtils.formatDateTime(c,updated,
        android.text.format.DateUtils.FORMAT_SHOW_TIME or android.text.format.DateUtils.FORMAT_SHOW_DATE)
      views.setTextViewText(R.id.widget_title, if (running < 0) "Lumen · Open to refresh" else "Lumen · $time")
      views.setTextViewText(R.id.widget_activity, if(running < 0) "Open Inbox" else "$running running · ${state.getInt("asks",0)} approvals")
      views.setTextViewText(R.id.widget_quota, if(running>=0 && quota in 0..100) "Lowest quota · $quota% left" else "No quota reported")
      fun open(place:String):PendingIntent {
        val i = Intent(Intent.ACTION_VIEW,Uri.parse("lumen-community://$place"),c,MainActivity::class.java)
          .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
        return PendingIntent.getActivity(c,place.hashCode(),i,PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
      }
      views.setOnClickPendingIntent(R.id.widget_box,open("inbox"))
      views.setOnClickPendingIntent(R.id.widget_new,open("new"))
      manager.updateAppWidget(ids,views)
    }
  }
}
