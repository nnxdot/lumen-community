package fyi.nnx.lumen.next

// Round 9, lane voice: Android's own speech for the page (src/lib/voice/native.ts), kept on the phone.
// - Hearing: the system's on-device recogniser only (createOnDeviceSpeechRecognizer, Android 12 and newer). A phone
//   whose recogniser works only online says "online" and hears nothing: Lumen never sends what she says anywhere.
//   Where the language can be downloaded for the device (Android 13 and newer), "download", and only `install`, from
//   her key, asks the system to fetch it.
// - Speaking: TextToSpeech with a voice that is installed and needs no network, never one that does.
// - The microphone is asked for with the system's own prompt the first time she presses the mic key.
// - r23-dictionary: `listen` takes the words her dictionary says to expect (JSON, at most 100), given to the
//   recogniser as EXTRA_BIASING_STRINGS on Android 13 and newer; older phones hear without them.
// The page hears back through window.__lumenSpeech(json). WRITTEN AND NEVER BUILT: the lane had no Android SDK.

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.speech.RecognitionListener
import android.speech.RecognitionSupport
import android.speech.RecognitionSupportCallback
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.speech.tts.Voice
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.core.content.ContextCompat
import org.json.JSONArray
import org.json.JSONObject

class Speech(
  private val activity: MainActivity,
  private val web: WebView,
  /** Asks for the microphone with the system's prompt; answers whether it was given. */
  private val askMic: (answer: (Boolean) -> Unit) -> Unit,
) {
  private val main = Handler(Looper.getMainLooper())
  private var tts: TextToSpeech? = null
  private var ttsReady: Boolean? = null
  private val waitingTts = mutableListOf<(Boolean) -> Unit>()
  private var micRequest = 0L
  private var recognizer: SpeechRecognizer? = null

  private fun send(o: JSONObject) {
    val s = JSONObject.quote(o.toString())
    main.post { web.evaluateJavascript("window.__lumenSpeech && window.__lumenSpeech($s)", null) }
  }

  private fun withTts(then: (Boolean) -> Unit) {
    ttsReady?.let { return then(it) }
    waitingTts.add(then)
    if (tts != null) return
    tts = TextToSpeech(activity.applicationContext) { status ->
      main.post {
        val ok = status == TextToSpeech.SUCCESS
        ttsReady = ok
        if (ok) tts?.setOnUtteranceProgressListener(progress)
        waitingTts.toList().forEach { it(ok) }
        waitingTts.clear()
      }
    }
  }

  /** The voices that are on the phone and need no network. */
  private fun ownVoices(): List<Voice> = try {
    tts?.voices.orEmpty().filter { !it.isNetworkConnectionRequired && TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED !in it.features.orEmpty() }.sortedBy { it.name }
  } catch (_: Exception) { emptyList() }

  private fun recogniserIntent(lang: String, hints: List<String> = emptyList()) = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH).apply {
    putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
    putExtra(RecognizerIntent.EXTRA_LANGUAGE, lang)
    putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
    putExtra(RecognizerIntent.EXTRA_PREFER_OFFLINE, true)
    if (Build.VERSION.SDK_INT >= 33 && hints.isNotEmpty()) putStringArrayListExtra(RecognizerIntent.EXTRA_BIASING_STRINGS, ArrayList(hints))
  }

  /** r23-dictionary: the page's hints, bounded again: at most 100, each on one line of at most 60 characters. */
  private fun hintsOf(json: String?): List<String> = try {
    val a = JSONArray(json ?: "[]")
    (0 until a.length()).map { a.optString(it).trim() }.filter { it.isNotEmpty() && it.length <= 60 && it.none { c -> c.isISOControl() } }.distinct().take(100)
  } catch (_: Exception) { emptyList() }

  @JavascriptInterface
  fun caps(lang: String) = capabilities(lang)

  @JavascriptInterface
  fun playbackCaps() = capabilities(null)

  private fun capabilities(lang: String?) {
    main.post {
      withTts { ok ->
        val voices = JSONArray()
        if (ok) ownVoices().forEach { v -> voices.put(JSONObject().put("id", v.name).put("name", nameOf(v)).put("lang", v.locale.toLanguageTag())) }
        val speak = if (ok && voices.length() > 0) "yes" else "no-voices"
        val reply: (String) -> Unit = { listen ->
          send(JSONObject().put("kind", "caps").put("playbackOnly", lang == null).put("listen", listen).put("speak", speak).put("voices", voices))
        }
        if (lang == null) reply("none")
        else try { hears(lang, reply) } catch (_: Exception) { reply("none") }
      }
    }
  }

  /** Whether the phone hears her language on the device: yes, download, online or none. */
  private fun hears(lang: String, answer: (String) -> Unit) {
    if (!SpeechRecognizer.isRecognitionAvailable(activity)) return answer("none")
    if (Build.VERSION.SDK_INT < 31 || !SpeechRecognizer.isOnDeviceRecognitionAvailable(activity)) return answer("online")
    if (Build.VERSION.SDK_INT < 33) return answer("yes")
    val r = try { SpeechRecognizer.createOnDeviceSpeechRecognizer(activity) } catch (_: Exception) { return answer("online") }
    val tag = lang.lowercase()
    r.checkRecognitionSupport(recogniserIntent(lang), ContextCompat.getMainExecutor(activity), object : RecognitionSupportCallback {
      override fun onSupportResult(s: RecognitionSupport) {
        val has = { list: List<String> -> list.any { it.lowercase() == tag || it.lowercase().substringBefore('-') == tag.substringBefore('-') } }
        r.destroy()
        answer(when {
          has(s.installedOnDeviceLanguages) -> "yes"
          has(s.supportedOnDeviceLanguages) || has(s.pendingOnDeviceLanguages) -> "download"
          else -> "online"
        })
      }
      override fun onError(error: Int) {
        r.destroy()
        answer("yes")
      }
    })
  }

  /** Her key: the system fetches its on-device speech for the language (Android 13 and newer). */
  @JavascriptInterface
  fun install(lang: String) {
    main.post {
      if (Build.VERSION.SDK_INT < 33) return@post send(JSONObject().put("kind", "installed").put("ok", false))
      try {
        val r = SpeechRecognizer.createOnDeviceSpeechRecognizer(activity)
        r.triggerModelDownload(recogniserIntent(lang))
        r.destroy()
        send(JSONObject().put("kind", "installed").put("ok", true))
      } catch (_: Exception) {
        send(JSONObject().put("kind", "installed").put("ok", false))
      }
    }
  }

  @JavascriptInterface
  fun listen(lang: String, hintsJson: String?) {
    val hints = hintsOf(hintsJson)
    main.post {
      val request = ++micRequest
      if (ContextCompat.checkSelfPermission(activity, Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED) safeStart(lang, hints)
      else askMic { ok ->
        // Cancel, stop or a new hearing can precede the permission answer.
        if (request == micRequest) {
          if (ok) safeStart(lang, hints) else end("denied")
        }
      }
    }
  }

  private fun end(why: String?) {
    val o = JSONObject().put("kind", "end")
    if (why != null) o.put("why", why)
    send(o)
  }

  // Round 16 (lane android): the system's recogniser may throw where it is missing or busy; on the main thread that
  // ended the app. It now says "failed", as when there is none.
  private fun safeStart(lang: String, hints: List<String>) {
    try { start(lang, hints) } catch (_: Exception) {
      stopRecogniser()
      end("failed")
    }
  }

  private fun start(lang: String, hints: List<String>) {
    stopRecogniser()
    if (Build.VERSION.SDK_INT < 31 || !SpeechRecognizer.isOnDeviceRecognitionAvailable(activity)) return end("failed")
    val r = SpeechRecognizer.createOnDeviceSpeechRecognizer(activity)
    recognizer = r
    r.setRecognitionListener(object : RecognitionListener {
      override fun onReadyForSpeech(params: Bundle?) {}
      override fun onBeginningOfSpeech() {}
      override fun onRmsChanged(rmsdB: Float) {
        send(JSONObject().put("kind", "level").put("n", ((rmsdB + 2f) / 12f).coerceIn(0f, 1f).toDouble()))
      }
      override fun onBufferReceived(buffer: ByteArray?) {}
      override fun onEndOfSpeech() {}
      override fun onError(error: Int) {
        if (recognizer !== r) return
        stopRecogniser()
        end(when (error) {
          SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> "denied"
          SpeechRecognizer.ERROR_AUDIO -> "no-mic"
          SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT, SpeechRecognizer.ERROR_CLIENT -> null
          else -> "failed"
        })
      }
      override fun onResults(results: Bundle?) {
        if (recognizer !== r) return
        val text = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
        if (text.isNotBlank()) send(JSONObject().put("kind", "final").put("text", text))
        stopRecogniser()
        end(null)
      }
      override fun onPartialResults(partial: Bundle?) {
        if (recognizer !== r) return
        val text = partial?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull().orEmpty()
        if (text.isNotBlank()) send(JSONObject().put("kind", "part").put("text", text))
      }
      override fun onEvent(eventType: Int, params: Bundle?) {}
    })
    r.startListening(recogniserIntent(lang, hints))
  }

  private fun stopRecogniser() {
    val r = recognizer ?: return
    recognizer = null
    try { r.destroy() } catch (_: Exception) {}
  }

  /** Stop and keep the words: the last of them come in onResults. */
  @JavascriptInterface
  fun finish() {
    main.post {
      micRequest++
      val r = recognizer ?: return@post end(null)
      try { r.stopListening() } catch (_: Exception) {
        stopRecogniser()
        end("failed")
      }
    }
  }

  @JavascriptInterface
  fun cancel() {
    main.post {
      micRequest++
      try { recognizer?.cancel() } catch (_: Exception) {}
      stopRecogniser()
    }
  }

  // ---------- speaking ----------
  private val progress = object : UtteranceProgressListener() {
    override fun onStart(utteranceId: String) {}
    override fun onDone(utteranceId: String) {
      if (utteranceId.endsWith(".last")) send(JSONObject().put("kind", "said").put("id", utteranceId.substringBefore('.')).put("done", true))
    }
    @Deprecated("Deprecated in Java")
    override fun onError(utteranceId: String) {
      send(JSONObject().put("kind", "said").put("id", utteranceId.substringBefore('.')).put("done", false))
    }
    override fun onStop(utteranceId: String, interrupted: Boolean) {
      send(JSONObject().put("kind", "said").put("id", utteranceId.substringBefore('.')).put("done", false))
    }
    override fun onRangeStart(utteranceId: String, start: Int, end: Int, frame: Int) {
      val base = utteranceId.substringAfter('.').substringBefore('.').toIntOrNull() ?: 0
      send(JSONObject().put("kind", "word").put("id", utteranceId.substringBefore('.')).put("at", base + start))
    }
  }

  @JavascriptInterface
  fun say(id: String, text: String, voice: String, rate: Double) {
    main.post {
      withTts { ok ->
        val t = tts
        val own = ownVoices()
        // Only a voice of the phone's own: the one she chose, else the default if it is one, else the first.
        val v = own.firstOrNull { it.name == voice } ?: t?.defaultVoice?.takeIf { d -> own.any { it.name == d.name } } ?: own.firstOrNull()
        if (!ok || t == null || v == null) return@withTts send(JSONObject().put("kind", "said").put("id", id).put("done", false))
        t.voice = v
        t.setSpeechRate(rate.toFloat().coerceIn(0.5f, 2f))
        val max = TextToSpeech.getMaxSpeechInputLength() - 1
        val pieces = text.chunked(max)
        var at = 0
        pieces.forEachIndexed { i, p ->
          val uid = "$id.$at" + if (i == pieces.lastIndex) ".last" else ""
          t.speak(p, if (i == 0) TextToSpeech.QUEUE_FLUSH else TextToSpeech.QUEUE_ADD, null, uid)
          at += p.length
        }
      }
    }
  }

  @JavascriptInterface
  fun hush() {
    main.post { try { tts?.stop() } catch (_: Exception) {} }
  }

  private fun nameOf(v: Voice): String {
    val l = v.locale
    val n = v.name.substringAfterLast('#').substringAfterLast('-').replaceFirstChar { it.uppercase() }
    return "${l.getDisplayLanguage(l).replaceFirstChar { it.uppercase() }} (${l.country}) $n".trim()
  }

  fun close() {
    micRequest++
    stopRecogniser()
    try { tts?.shutdown() } catch (_: Exception) {}
    tts = null
  }
}
