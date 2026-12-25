package fyi.nnx.lumen.next

import android.app.PendingIntent
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.service.quicksettings.TileService

/**
 * Quick Settings tiles (PLATFORM-16): New thread and the Inbox. Each opens its place as a link does (src/links.rs),
 * after the phone is unlocked; neither acts by itself. The old Lumen's Stop Agents tile is not here: a tile may not
 * change anything.
 */
abstract class PlaceTile(private val link: String) : TileService() {
  override fun onClick() {
    super.onClick()
    val i = Intent(Intent.ACTION_VIEW, Uri.parse(link), this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    unlockAndRun {
      if (Build.VERSION.SDK_INT >= 34) {
        startActivityAndCollapse(PendingIntent.getActivity(this, link.hashCode(), i, PendingIntent.FLAG_IMMUTABLE))
      } else {
        @Suppress("DEPRECATION", "StartActivityAndCollapseDeprecated")
        startActivityAndCollapse(i)
      }
    }
  }
}

class NewThreadTile : PlaceTile("lumen-community://new")
class InboxTile : PlaceTile("lumen-community://inbox")
