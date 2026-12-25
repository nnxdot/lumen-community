package fyi.nnx.lumen.next

import org.json.JSONObject

/** A text field of a notice's JSON: a missing or null field is [fallback], never the word "null" (Android's
 *  `optString` turns JSON null into "null"; Sam, 2026-12-04: a finished turn's notice said "null"). */
internal fun JSONObject.text(name: String, fallback: String = ""): String =
  if (isNull(name)) fallback else optString(name, fallback)
