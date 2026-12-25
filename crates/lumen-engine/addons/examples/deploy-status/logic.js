// Deploy status: the newest deploys of one Vercel project or one Netlify site, through the engine's proxy
// (lumen.fetch reaches only the hosts she granted; the token is {{secret:DEPLOY_TOKEN}}, filled in by the engine).
//   Vercel:  GET https://api.vercel.com/v6/deployments?limit=N[&projectId=…][&teamId=…]
//            → {deployments: [{uid, name, url, created, state | readyState, meta}]}
//   Netlify: GET https://api.netlify.com/api/v1/sites/{site}/deploys?per_page=N
//            → [{id, state, created_at, deploy_ssl_url, branch, title, commit_ref, error_message}]

const SHOW = 8;
const TONE = {
  READY: "ok", ready: "ok",
  ERROR: "bad", error: "bad", CANCELED: "bad", rejected: "bad",
  BUILDING: "working", INITIALIZING: "working", QUEUED: "working",
  building: "working", enqueued: "working", new: "working", uploading: "working", uploaded: "working",
  processing: "working", preparing: "working",
};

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

const auth = { Authorization: "Bearer {{secret:DEPLOY_TOKEN}}", Accept: "application/json" };

async function config() {
  const c = (await lumen.storage.get("config")) || {};
  return { provider: c.provider === "netlify" ? "netlify" : "vercel", project: c.project || "", team: c.team || "" };
}

async function getConfig() {
  return config();
}

async function setConfig(event, args) {
  const c = {
    provider: args && args.provider === "netlify" ? "netlify" : "vercel",
    project: String((args && args.project) || "").trim().slice(0, 120),
    team: String((args && args.team) || "").trim().slice(0, 120),
  };
  await lumen.storage.set("config", c);
  return c;
}

async function get(url) {
  const r = await lumen.fetch(url, { method: "GET", headers: auth });
  if (r.status === 401 || r.status === 403) throw new Error("The token was refused: set DEPLOY_TOKEN again on this add-on's page.");
  if (r.status === 404) throw new Error("Not found: check the project or site.");
  if (r.status !== 200) throw new Error("The host answered " + r.status + ".");
  return JSON.parse(bodyText(r));
}

async function deployments() {
  const c = await config();
  if (c.provider === "netlify") {
    if (!c.project) throw new Error("Set the Netlify site (its name or id) first.");
    const list = await get(`https://api.netlify.com/api/v1/sites/${encodeURIComponent(c.project)}/deploys?per_page=${SHOW}`);
    return {
      provider: "Netlify",
      deploys: (Array.isArray(list) ? list : []).slice(0, SHOW).map((d) => ({
        id: String(d.id || ""),
        what: d.title || d.commit_ref || d.branch || "Deploy",
        branch: d.branch || "",
        state: String(d.state || "unknown"),
        tone: TONE[d.state] || "info",
        at: Date.parse(d.created_at) || 0,
        url: d.deploy_ssl_url || d.deploy_url || "",
        note: d.error_message || "",
      })),
    };
  }
  let url = `https://api.vercel.com/v6/deployments?limit=${SHOW}`;
  if (c.project) url += `&projectId=${encodeURIComponent(c.project)}`;
  if (c.team) url += `&teamId=${encodeURIComponent(c.team)}`;
  const j = await get(url);
  return {
    provider: "Vercel",
    deploys: ((j && j.deployments) || []).slice(0, SHOW).map((d) => {
      const state = String(d.state || d.readyState || "unknown");
      const m = d.meta || {};
      return {
        id: String(d.uid || ""),
        what: m.githubCommitMessage || m.gitlabCommitMessage || d.name || "Deploy",
        branch: m.githubCommitRef || m.gitlabCommitRef || "",
        state,
        tone: TONE[state] || "info",
        at: Number(d.created || d.createdAt) || 0,
        url: d.url ? "https://" + d.url : "",
        note: "",
      };
    }),
  };
}
