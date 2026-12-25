import type { RequestPending, Scope } from '../../protocol/types';
import { WRC } from '../../tools/words-reach-computers';
import { WCU } from '../../computer/words-r27-computer';

// Match the engine's grant key. Never infer a wider grant from a command or path.
export function approvalScope(pd: RequestPending, scope: Scope, project?: string): string {
  const r = pd.reach;
  if (r) {
    if (scope === 'thread') return WRC.scope.thread(r.computer)[1];
    if (scope === 'computer') return WRC.scope.computer(r.computer)[1];
    if (scope === 'read') return WRC.scope.read()[1];
    return WRC.scope.once(r.agentName || r.agentId || 'the agent', r.computer, r.action)[1];
  }
  const c = pd.computer;
  if (c) {
    if (scope === 'computer') return WCU.scopeAlways(c.computer);
    return scope === 'thread' || (c.level === 'auto' && !c.alwaysAsk && !c.more)
      ? WCU.scopeThread(c.app) : WCU.scopeOnce(c.app);
  }
  if (scope === 'once') return pd.tool === 'run' ? 'One command, this time only' : 'This request only';
  const where = scope === 'project' ? 'Every thread in ' + (project || 'this project') : 'This thread and its helpers';
  const key = pd.always?.trim();
  if (!key) return where + ' · This exact request';
  const action = {
    run:'Commands starting with', edit:'Edit files in', write:'Write files in', read:'Read files in', fetch:'Fetch from',
    other:'Use', plan:'Build', reach:'Reach', computer:'Use'
  }[pd.tool];
  return where + ' · ' + action + ' ' + key;
}
