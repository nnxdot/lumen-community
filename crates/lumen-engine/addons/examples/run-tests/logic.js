// Run tests: after an agent's turn finishes in a project, runs the command she set for that project and posts the
// result in the thread. lumen.run asks her exactly as an agent's command asks (the same card, the same Allow), at the
// level the project's threads use; this add-on can't answer that card or skip it.

const KEEP = 40;            // lines of output posted when tests fail
const STALE = 30 * 60e3;    // a run marked running longer than this is taken as gone

function fence(text) {
  // Output inside a ``` block can't close it early.
  return String(text).replace(/```/g, "`​``");
}

function tail(out) {
  const lines = String(out || "").replace(/\s+$/, "").split("\n");
  const t = lines.slice(-KEEP).join("\n");
  return (lines.length > KEEP ? "…\n" : "") + (t.length > 3000 ? "…" + t.slice(-3000) : t);
}

async function command(projectId) {
  const c = await lumen.storage.get("cmd:" + projectId);
  return typeof c === "string" && c.trim() ? c.trim() : null;
}

async function runFor(projectId, threadId, why) {
  const cmd = await command(projectId);
  if (!cmd) return { ran: false, why: "No test command is set for this project." };
  const busy = await lumen.storage.get("running:" + projectId);
  if (busy && lumen.now() - busy < STALE) return { ran: false, why: "Tests are already running for this project." };
  await lumen.storage.set("running:" + projectId, lumen.now());
  try {
    const r = await lumen.run(projectId, cmd);
    const ok = r.exitCode === 0;
    const last = { ok, exitCode: r.exitCode, cmd, at: lumen.now(), output: tail(r.output) };
    if (threadId) {
      await lumen.storage.set("last:" + threadId, last);
      await lumen.post(threadId, ok
        ? `Tests passed: \`${cmd}\``
        : `Tests failed (exit ${r.exitCode}): \`${cmd}\`\n\n\`\`\`\n${fence(last.output)}\n\`\`\``);
      if (!ok) await lumen.notify("Tests failed", `${cmd} exited ${r.exitCode}`, { threadId });
    }
    lumen.say("setup", { threadId, last });
    lumen.log(`${why}: ${cmd} → ${r.exitCode}`);
    return { ran: true, last };
  } finally {
    await lumen.storage.delete("running:" + projectId);
  }
}

// hook turn.finished: {when, threadId, projectId, agentId, at}
async function afterTurn(event) {
  if (!event || !event.projectId || !event.threadId) return;
  if ((await lumen.storage.get("off:" + event.projectId)) === true) return;
  return runFor(event.projectId, event.threadId, "after a turn");
}

// badge, per thread: the last result there.
async function badge(event) {
  const last = event && event.threadId ? await lumen.storage.get("last:" + event.threadId) : null;
  if (!last) return null;
  return last.ok ? { text: "tests pass", tone: "ok" } : { text: "tests fail", tone: "bad" };
}

// The pane's own calls (lumen.call from pane.html).
async function settings(event, args) {
  const p = args && args.projectId;
  if (!p) return { cmd: null };
  return { cmd: await command(p), off: (await lumen.storage.get("off:" + p)) === true, last: args.threadId ? await lumen.storage.get("last:" + args.threadId) : null };
}

async function save(event, args) {
  const p = args && args.projectId;
  if (!p) throw new Error("No project: open a thread in a project first.");
  const cmd = String((args && args.cmd) || "").trim().slice(0, 500);
  if (cmd) await lumen.storage.set("cmd:" + p, cmd); else await lumen.storage.delete("cmd:" + p);
  await lumen.storage.set("off:" + p, !!(args && args.off));
  return settings(event, args);
}

// addon.call answers within 2 s, and a run waits for her Allow and then the tests: it starts the run and returns;
// the result comes to the pane by lumen.say.
async function runNow(event, args) {
  if (!args || !args.projectId) throw new Error("No project: open a thread in a project first.");
  const cmd = await command(args.projectId);
  if (!cmd) return { started: false, why: "No test command is set for this project." };
  runFor(args.projectId, args.threadId, "run now")
    .then((r) => { if (!r.ran) lumen.say("setup", { threadId: args.threadId, why: r.why }); })
    .catch((e) => lumen.say("setup", { threadId: args.threadId, why: String(e && e.message ? e.message : e) }));
  return { started: true, why: "Running " + cmd + "… it asks you first." };
}
