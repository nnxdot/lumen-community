// Round 16 (recover): how long the app waits for the engine before it gives up on a call, and which calls are safe to
// send again. No call waits for ever: a control that started one is usable again, with the reason, when it ends.
//
// - Most calls: 30 s. The engine answers nearly all in well under a second.
// - Calls that do real work (a check of every agent, a backup, git, a clone, an install, a cloud server, an import):
//   10 minutes, since a slow disk or network is not a broken engine.
// - Calls that wait on a person (a sign-in in a browser, another device's approval, a join): 30 minutes.
// - A read (`sync`, `*.get`, `*.list` and the like) that times out is sent once more after a short pause.
//
// Beside the limits, a heartbeat (frames.ts): while a call has waited past HEARTBEAT_AFTER, `engine.ping` asks whether
// the engine is there at all (the engine answers it at once, beside whatever else it does). Two that go unanswered
// mean the engine or the connection stopped answering: every call that waits ends with that reason and the app says
// it is reconnecting. The foreground native app also probes quiet event streams, even between requests.

export const LIMIT_MS = 30_000;
export const WORK_MS = 10 * 60_000;
export const PERSON_MS = 30 * 60_000;
export const HEARTBEAT_AFTER_MS = 3_000;
export const PING_MS = 3_500;

const PERSON = /^(account\.(signin|ask|join\.)|set\.(join|ask)|github\.(signin|auth|device)|cloud\.token|remote\.pair|agent\.signIn|pending\.get)/;
const WORK =
  /^(agents\.refresh|agent\.(install|update|plan|path)|health\.(check|repair|report)|backup\.|engine\.restart|git\.|pr\.|github\.|gitops\.|project\.(clone|make|add|run|scripts|suggested)|import\.|cloud\.|machine\.|update\.|bot\.(call|send|search)|preview\.|review\.|files\.|thread\.(create|fork|export|undo|undoTurn|isolate|merge|discard|restore)|search|attachment\.|mcp\.|tools\.|setup\.|set\.)/;
const READ = /^(sync|hello|[a-z]+(\.[a-zA-Z]+)*\.(get|list|jobs|state))$/;

let scale = 1;
/** The checks' `?callLimit=<fraction>` (never in the app's own build): every limit made shorter. */
export function setLimitScale(x: number) {
  if (isFinite(x) && x > 0 && x <= 1) scale = x;
}
export const limitScale = () => scale;

/** How long a call to `method` may wait for its answer. `scale` (the checks' `?callLimit=`) shortens every limit. */
export function limitFor(method: string, scale = limitScale()): number {
  const ms = PERSON.test(method) ? PERSON_MS : WORK.test(method) ? WORK_MS : LIMIT_MS;
  return Math.max(200, Math.round(ms * scale));
}

/** Whether a call that timed out may be sent again: it only reads. */
export function retryable(method: string): boolean {
  return READ.test(method);
}

/** The reason a call gave up, in her words (EngineError 'unavailable': app.fail says it as it is). */
export function tookTooLong(ms: number): string {
  const s = Math.round(ms / 1000);
  return s >= 120 ? `Lumen's engine did not answer in ${Math.round(s / 60)} minutes. Try again.` : `Lumen's engine did not answer in ${s} seconds. Try again.`;
}
export const STOPPED_ANSWERING = "Lumen's engine stopped answering. Reconnecting…";
