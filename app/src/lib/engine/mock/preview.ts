// The Preview pane in the MockEngine (PREVIEW.md): a thread's address set and cleared, judged by the same rule as the
// engine's (loopback http, a port, never Lumen's own), and a verdict: the demo's server answers at port 5173 and
// nothing else answers. There is no forward: the pane shows a made-up page for the demo. Loaded the first time a
// preview method is called.
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { MockThread } from './world';

interface Inside {
  threads: Map<string, MockThread>;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
}

const NEVER = [47300, 47610, 47611, 47640, 47970];

/** The judge's reading of an address, as the engine's judge.rs writes it, or its refusal in words. */
export function judge(raw: string): string {
  let t = raw.trim();
  if (!t) throw new EngineError('bad-request', 'There is no address.');
  if (/^file:/i.test(t)) throw new EngineError('bad-request', 'A file is never shown in the pane: only a page a server on this computer serves.');
  if (/^https:\/\//i.test(t)) throw new EngineError('bad-request', 'The pane shows http pages only, and this one is https. Serve it over http to show it here.');
  if (!/^[a-z]+:\/\//i.test(t)) t = 'http://' + t;
  const m = /^http:\/\/([^/?#]*)([^#]*)/i.exec(t);
  if (!m) throw new EngineError('bad-request', 'A address of that kind is not shown in the pane: only http.');
  const auth = m[1];
  if (auth.includes('@')) throw new EngineError('bad-request', 'An address with a name or a password in it is not taken.');
  const hm = /^(\[[^\]]+\]|[^:]+)(?::(\d+))?$/.exec(auth);
  const host = (hm?.[1] ?? '').toLowerCase();
  const ok = host === 'localhost' || host === '0.0.0.0' || host === '[::1]' || /^127\.\d+\.\d+\.\d+$/.test(host);
  if (!ok) throw new EngineError('bad-request', `Only this computer's own addresses are shown: localhost, 127.0.0.1 or [::1]. ${hm?.[1] ?? auth} is not one.`);
  const port = hm?.[2] ? Number(hm[2]) : 80;
  if (!(port > 0 && port < 65536)) throw new EngineError('bad-request', `${hm?.[2]} is not a port.`);
  if (NEVER.includes(port)) throw new EngineError('bad-request', `Port ${port} is Lumen's own, and it is never shown in the pane.`);
  let path = m[2] || '/';
  if (path.startsWith('?')) path = '/' + path;
  return `http://${host === '0.0.0.0' ? 'localhost' : host}:${port}${path}`;
}

export function handle(m: Inside, method: P.Method, p: Record<string, unknown>): unknown {
  const th = m.threads.get(String(p.threadId ?? ''));
  switch (method) {
    case 'preview.set': {
      if (!th) throw new EngineError('not-found', 'no thread');
      const url = typeof p.url === 'string' && p.url.trim() ? judge(p.url) : undefined;
      const preview: P.ThreadPreview = { ...(url ? { url } : {}), by: 'person', at: Date.now(), ...(th.shell.preview?.noticed ? { noticed: th.shell.preview.noticed } : {}) };
      th.shell = { ...th.shell, preview };
      m.emit('shell', { thread: th.shell });
      return { preview };
    }
    case 'preview.check': {
      if (!th) throw new EngineError('not-found', 'no thread');
      const url = typeof p.url === 'string' ? p.url : th.shell.preview?.url;
      if (url && url !== th.shell.preview?.url && !th.shell.preview?.noticed?.includes(url)) throw new EngineError('bad-request', 'Unknown page');
      if (!url) return { state: 'none' };
      const port = Number(/:(\d+)/.exec(url.slice(7))?.[1] ?? 80);
      // Round 17 (lane compose): a checker stops the demo's server by naming its port here (a stand-in for one that ended).
      const stopped = (globalThis as { __lumenPreviewStopped?: Set<number> }).__lumenPreviewStopped;
      return port === 5173 && !stopped?.has(port) ? { state: 'ok', url } : { state: 'down', url, reason: `The server at ${new URL(url).host} is not answering.` };
    }
    case 'preview.watch':
      // The demo's files never change: a watch is taken and tells nothing.
      if (!th) throw new EngineError('not-found', 'no thread');
      return {};
    default:
      throw new EngineError('unavailable', 'the demo has no forward');
  }
}
