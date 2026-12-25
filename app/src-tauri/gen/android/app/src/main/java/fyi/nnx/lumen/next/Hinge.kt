package fyi.nnx.lumen.next

import android.app.Activity
import android.view.View
import androidx.core.content.ContextCompat
import androidx.core.util.Consumer
import androidx.window.java.layout.WindowInfoTrackerCallbackAdapter
import androidx.window.layout.FoldingFeature
import androidx.window.layout.WindowInfoTracker
import androidx.window.layout.WindowLayoutInfo

/**
 * Round 13 (lane phone, 10): a foldable's fold as Jetpack WindowManager reports it, told to the page
 * (src/lib/phone/posture.svelte.ts) in the page's own CSS pixels: where the fold is, which way it runs, and whether the
 * device is half open (book mode with it up and down, tabletop with it across). Listened for while the activity is
 * started; the last one is kept for the page to ask at its start. `null` where the screen has no fold (a phone, a
 * closed Fold's cover screen, a window that does not cross the fold).
 */
class Hinge(private val activity: Activity, private val view: () -> View?, private val tell: (String) -> Unit) {
  // Made on first start, never in the constructor, and any failure (a missing class is an Error, not an Exception)
  // leaves the app without book mode instead of closing it.
  private var tracker: WindowInfoTrackerCallbackAdapter? = null
  private val listener = Consumer<WindowLayoutInfo> { info -> try { changed(info) } catch (_: Throwable) {} }
  private var listening = false
  private var info: WindowLayoutInfo? = null

  /** The last fold, as the page reads it ("null" for none). */
  @Volatile
  var last: String = "null"
    private set

  fun start() {
    if (listening) return
    try {
      val t = tracker ?: WindowInfoTrackerCallbackAdapter(WindowInfoTracker.getOrCreate(activity)).also { tracker = it }
      t.addWindowLayoutInfoListener(activity, ContextCompat.getMainExecutor(activity), listener)
      listening = true
    } catch (e: Throwable) {
      android.util.Log.w("LumenNext", "no fold information: $e")
    }
  }

  fun stop() {
    if (!listening) return
    try { tracker?.removeWindowLayoutInfoListener(listener) } catch (_: Throwable) {}
    listening = false
  }

  /** The web view moved or changed size in the window: the fold, in its pixels, again. */
  fun again() {
    try { info?.let { changed(it) } } catch (_: Throwable) {}
  }

  private fun changed(info: WindowLayoutInfo) {
    this.info = info
    val f = info.displayFeatures.filterIsInstance<FoldingFeature>().firstOrNull()
    val json = if (f == null) "null" else {
      // The fold's bounds are the window's; the page's pixels are the web view's, at the screen's density.
      val at = IntArray(2)
      view()?.getLocationInWindow(at)
      val d = activity.resources.displayMetrics.density.takeIf { it > 0f } ?: 1f
      val b = f.bounds
      val state = if (f.state == FoldingFeature.State.HALF_OPENED) "half" else "flat"
      val way = if (f.orientation == FoldingFeature.Orientation.HORIZONTAL) "horizontal" else "vertical"
      "{\"state\":\"$state\",\"orientation\":\"$way\",\"separating\":${f.isSeparating}," +
        "\"left\":${(b.left - at[0]) / d},\"top\":${(b.top - at[1]) / d},\"right\":${(b.right - at[0]) / d},\"bottom\":${(b.bottom - at[1]) / d}}"
    }
    if (json == last) return
    last = json
    tell(json)
  }
}
