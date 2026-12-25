// Where the pane's frame gets its page (PREVIEW.md, "The forward"). The app's shell runs the forwarder on every
// platform (Shell.previewOpen): the page is served at an origin of its own on this device's loopback. In a browser the
// checks give one with ?forward=<port> (lumen-preview-forward, the same forwarder as a program). The MockEngine's demo
// shows a made-up page. Anywhere else there is none, and the pane says so.
import { getShell } from '../shell/index';
import type { PreviewOpened } from '../shell/types';

export type Opened = PreviewOpened | { demo: true } | null;

function forwardPort(): number | null {
  const v = new URLSearchParams(location.search).get('forward');
  const n = v ? Number(v) : NaN;
  return Number.isInteger(n) && n > 0 && n < 65536 ? n : null;
}

export async function openForward(threadId: string, mock: boolean): Promise<Opened> {
  const shell = await getShell();
  if (shell.previewOpen) return shell.previewOpen(threadId);
  const port = forwardPort();
  if (port) {
    const r = await fetch(`http://127.0.0.1:${port}/open?thread=${encodeURIComponent(threadId)}`);
    const j = await r.json();
    if (!r.ok) throw new Error(j.error ?? 'the forward failed');
    return j as PreviewOpened;
  }
  return mock ? { demo: true } : null;
}

export function closeForward(threadId: string) {
  void getShell().then((shell) => {
    if (shell.previewClose) return shell.previewClose(threadId);
    const port = forwardPort();
    if (port) void fetch(`http://127.0.0.1:${port}/close?thread=${encodeURIComponent(threadId)}`).catch(() => {});
  });
}

/** The MockEngine's made-up page. */
export const DEMO_PAGE = `<!doctype html><meta charset="utf-8"><style>body{font:15px system-ui,sans-serif;margin:0;color:#1c1c1b}
header{padding:14px 20px;border-bottom:1px solid #ededeb;font-weight:600}main{padding:28px 20px;max-width:560px}
h1{font-size:26px;margin:0 0 8px}p{color:#595956;line-height:1.5}button{font:inherit;height:34px;padding:0 14px;border-radius:9px;border:0;background:#1d1d1c;color:#fff}</style>
<header>Acme Billing</header><main><h1>Invoices, sent on time.</h1><p>A page the demo's agent made. In the app, the agent's own dev server shows here.</p><button>Start a trial</button></main>`;
