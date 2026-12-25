package fyi.nnx.lumen.next

import android.content.Context
import com.google.firebase.messaging.FirebaseMessaging
import com.google.firebase.messaging.FirebaseMessagingService
import com.google.firebase.messaging.RemoteMessage

/**
 * Push through Firebase Cloud Messaging (docs/PUSH.md), only in a build made with `-PlumenPush=fcm` and the four
 * values of the owner's Firebase project (build.gradle.kts). No google-services.json and no Google services Gradle
 * plugin: the four values become the string resources Firebase reads at start (google_app_id, google_api_key,
 * gcm_defaultSenderId, project_id), which is all that plugin makes.
 */
object PushBackend {
  const val BUILT = true

  /** At the activity's start: the shell hears that push is built, then the token, when Firebase has one. */
  fun start(context: Context) {
    PushNative.setBuilt()
    val app = context.applicationContext
    try {
      FirebaseMessaging.getInstance().token.addOnSuccessListener { t ->
        if (t != null) PushNative.token(PushNative.dirs(app), t)
      }
    } catch (_: Exception) {}
  }
}

/** Firebase's receiver: a new token, and each push, which carries only the sealed bytes under `lumen`. */
class LumenPushService : FirebaseMessagingService() {
  override fun onNewToken(token: String) {
    PushNative.token(PushNative.dirs(applicationContext), token)
  }

  override fun onMessageReceived(message: RemoteMessage) {
    val data = message.data["lumen"] ?: return
    PushNotices.handle(applicationContext, PushNative.receive(PushNative.dirs(applicationContext), data))
  }
}
