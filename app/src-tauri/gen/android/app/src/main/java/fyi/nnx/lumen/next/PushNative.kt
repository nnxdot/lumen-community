package fyi.nnx.lumen.next

import android.content.Context

/**
 * The shell's push code in Rust (src-tauri/src/push.rs, docs/PUSH.md), reached from a push receiver or a notice's
 * button, often in a process where no activity, page or connection exists. Loading the library runs none of the app.
 */
object PushNative {
  init {
    System.loadLibrary("lumen_next_lib")
  }

  /** Where the pairing may be: Tauri's own data folder and the files folder, in case they differ. */
  fun dirs(context: Context): Array<String> =
    arrayOf(context.dataDir.absolutePath, context.filesDir.absolutePath)

  /** A push receiver is in this build. */
  external fun setBuilt()
  /** The system gave a push token. */
  external fun token(dirs: Array<String>, token: String)
  /** What a push says to do, as JSON (`{"show": …}` or `{"cancel": …}`), or null for nothing. Its keys are answered
   *  by PushActionReceiver through StayNative.act. */
  external fun receive(dirs: Array<String>, data: String): String?
}
