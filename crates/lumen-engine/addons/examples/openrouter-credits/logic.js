// OpenRouter credits: a usage meter from OpenRouter's credits endpoint (GET /api/v1/credits, which answers
// {data: {total_credits, total_usage}} in US dollars). The key is a secret she types into this add-on's page in
// Settings → Add-ons; the engine puts it into the header where {{secret:OPENROUTER_API_KEY}} stands, and it never
// reaches this script, a screen or a phone.

const URL_CREDITS = "https://openrouter.ai/api/v1/credits";

// addon.fetch answers with the body in base64 (ADDONS.md §4); QuickJS has no atob or TextDecoder, so this reads it.
function bodyText(r) {
  // ADDONS.md Amendment 2.4: the body is the text itself when it reads as UTF-8 (base64: false), else base64.
  if (r.base64 === false && typeof r.body === "string") return r.body;
  if (typeof r.text === "string") return r.text;
  const s = String(r.body || "").replace(/[^A-Za-z0-9+/]/g, "");
  const A = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
  const bytes = [];
  for (let i = 0; i < s.length; i += 4) {
    const n = (A.indexOf(s[i]) << 18) | (A.indexOf(s[i + 1]) << 12) | ((A.indexOf(s[i + 2]) & 63) << 6) | (A.indexOf(s[i + 3]) & 63);
    bytes.push((n >> 16) & 255);
    if (i + 2 < s.length) bytes.push((n >> 8) & 255);
    if (i + 3 < s.length) bytes.push(n & 255);
  }
  let out = "";
  for (let i = 0; i < bytes.length; ) {
    const b = bytes[i++];
    if (b < 128) out += String.fromCharCode(b);
    else if (b < 224) out += String.fromCharCode(((b & 31) << 6) | (bytes[i++] & 63));
    else if (b < 240) out += String.fromCharCode(((b & 15) << 12) | ((bytes[i++] & 63) << 6) | (bytes[i++] & 63));
    else {
      const c = (((b & 7) << 18) | ((bytes[i++] & 63) << 12) | ((bytes[i++] & 63) << 6) | (bytes[i++] & 63)) - 0x10000;
      out += String.fromCharCode(0xd800 + (c >> 10), 0xdc00 + (c & 1023));
    }
  }
  return out;
}

async function credits() {
  const r = await lumen.fetch(URL_CREDITS, {
    method: "GET",
    headers: { Authorization: "Bearer {{secret:OPENROUTER_API_KEY}}", Accept: "application/json" },
  });
  if (r.status === 401 || r.status === 403) throw new Error("OpenRouter refused the key: set OPENROUTER_API_KEY again on this add-on's page.");
  if (r.status !== 200) throw new Error("OpenRouter answered " + r.status + ".");
  const j = JSON.parse(bodyText(r));
  const d = (j && j.data) || {};
  const limit = Number(d.total_credits), used = Number(d.total_usage);
  if (!isFinite(limit) || !isFinite(used)) throw new Error("OpenRouter's answer had no credits in it.");
  return { used: Math.round(used * 100) / 100, limit: Math.round(limit * 100) / 100, unit: "USD" };
}
