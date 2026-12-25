package fyi.nnx.lumen.next

import android.content.Context

/**
 * The default build's push (docs/PUSH.md): none. It has no Firebase and no push receiver, so the shell says "Push is
 * not set up in this build". The build made with `-PlumenPush=fcm` has the real one (src/fcm).
 */
object PushBackend {
  const val BUILT = false

  fun start(@Suppress("UNUSED_PARAMETER") context: Context) {}
}
