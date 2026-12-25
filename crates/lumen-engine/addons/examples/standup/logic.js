// Standup: `/standup` puts a standup draft in the composer, made from the threads that moved since yesterday.
// `/standup 3` looks three days back. It only reads threads (permission threads: read) and never sends anything:
// the text lands in the composer, and she decides what to do with it.

const DAY = 24 * 60 * 60 * 1000;
const NEEDS = { request: "waits for an Allow", question: "has a question for you", failure: "failed", review: "is ready to review" };

// Midnight, local time, `back` days ago. The engine's clock is the only clock (lumen.now()).
function since(back) {
  const d = new Date(lumen.now());
  d.setHours(0, 0, 0, 0);
  return d.getTime() - (back - 1) * DAY;
}

function line(t) {
  const c = t.change;
  const changed = c && c.files ? ` (${c.files} file${c.files === 1 ? "" : "s"}, +${c.add} -${c.del})` : "";
  return `- ${t.title || "Untitled thread"}${changed}`;
}

async function standup(event, args) {
  const raw = typeof args === "string" ? args : (args && args.args) || "";
  const n = Math.max(1, Math.min(14, parseInt(String(raw).trim(), 10) || 1));
  const from = since(n);
  const threads = (await lumen.threads.list({ limit: 200 })) || [];
  const moved = threads.filter((t) => (t.updatedAt || 0) >= from - DAY);
  const done = moved.filter((t) => t.done || (t.run === "idle" && !(t.attention && NEEDS[t.attention.kind])));
  const working = moved.filter((t) => t.run === "working" || t.run === "waiting");
  const stuck = threads.filter((t) => t.attention && NEEDS[t.attention.kind]);
  const day = new Date(lumen.now()).toISOString().slice(0, 10);
  const out = [`Standup for ${day}${n > 1 ? ` (the last ${n} days)` : ""}`, ""];
  out.push("Done", ...(done.length ? done.slice(0, 12).map(line) : ["- Nothing finished"]), "");
  out.push("Doing", ...(working.length ? working.slice(0, 12).map(line) : ["- Nothing running"]), "");
  out.push("Stuck", ...(stuck.length ? stuck.slice(0, 12).map((t) => `- ${t.title || "Untitled thread"}: ${NEEDS[t.attention.kind]}`) : ["- Nothing"]));
  lumen.log(`standup: ${moved.length} moved, ${stuck.length} stuck`);
  return out.join("\n");
}
