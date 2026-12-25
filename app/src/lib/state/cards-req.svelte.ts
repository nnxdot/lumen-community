// Round 9, lane cards: what a request and a failure need at first paint (Deny with words, Allow everything held, the
// fix's Settings, Agents), in the first script; the question, plan and secret cards' actions are in cards.svelte.ts,
// loaded with those cards.
import type * as P from '../protocol/types';
import type { App } from './app.svelte';
import { WKR as WK } from '../words-cards-req';
import { openAgentFix } from './agent-jobs.svelte';

/** What was done, as a toast on a computer; a phone's and a Fold's page says it where the keys were (p11). Round 10
 *  (join): not when it was answered in the chat on screen, whose quiet record says it. */
export function told(app: App, text: string, id: string) {
  app.toldAnswer(id, text);
}

/** Deny with the words typed beside it (a request's "what to do instead", a plan's changes). */
export async function denyWith(app: App, id: string, pd: P.RequestPending, note: string) {
  const s = app.shells.get(id);
  if (!s) return;
  const n = note.trim();
  app.held = id;
  try {
    await app.engine.pendingAnswer({ id: pd.id, decision: 'deny', ...(n ? { note: n } : {}) });
  } catch (e) {
    app.held = null;
    return app.fail(e);
  }
  app.notes.delete(id);
  const agent = app.agentName(s.agentId);
  const plan = pd.tool === 'plan';
  const text = plan ? (n ? WK.changesSent : WK.keptPlanning) : n ? `Denied. ${WK.sentInstead(agent)}` : `Denied. Lumen told ${agent} not to.`;
  // A denial wears the quiet style, and so does a plan sent back: a decision, not a fault (POLISH.md 24).
  app.answers.set(id, { kind: 'request', pending: pd, text, next: true, quiet: true });
  told(app, plan ? text : n ? WK.sentInstead(agent) : 'Denied.', id);
}
/** Allow everything: this once, and the thread at Full access from now on (held, never one press). */
export async function allowAll(app: App, id: string, pd: P.RequestPending) {
  const s = app.shells.get(id);
  if (!s) return;
  app.held = id;
  try {
    await app.engine.pendingAnswer({ id: pd.id, decision: 'allow', scope: 'once', access: 'fullAccess' });
  } catch (e) {
    app.held = null;
    return app.fail(e);
  }
  app.answers.set(id, { kind: 'request', pending: pd, text: `${WK.allowedAll} ${app.agentName(s.agentId)} carries on.`, next: true });
  told(app, WK.allowedAll, id);
}
/** Settings, Agents, on that agent: where the engine can install and sign agents in (AGENTSETUP.md), the failure's key
 *  starts that flow; otherwise the agent's row is scrolled into view. Settings loads when first opened: the row is
 *  found once it is drawn, within a few frames, and nothing runs after. */
export function openAgentSettings(app: App, agentId: string, fix?: 'install' | 'signIn') {
  if (fix && app.has('agent-setup')) return openAgentFix(app, agentId, fix);
  app.openSettings('agents');
  const name = app.agentName(agentId);
  let tries = 0;
  const look = () => {
    const card = document.querySelector<HTMLElement>(`.arow[data-agent="${CSS.escape(agentId)}"]`) ?? [...document.querySelectorAll<HTMLElement>('.acard')].find((c) => c.querySelector('.anl b')?.textContent === name);
    if (card) return card.scrollIntoView({ block: 'center' });
    if (++tries < 90) requestAnimationFrame(look);
  };
  requestAnimationFrame(look);
}
