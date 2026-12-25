// Round 19, lane addons-screens (ADDONS.md §5, Amendment 1): `lumen.js`, the script the app puts first in every add-on
// frame. It runs inside the frame (an opaque origin: sandbox allow-scripts only), so it can reach nothing but its
// parent, and only by postMessage; every answer it gets is the host's, which checks the frame and the add-on's grants
// (bridge.ts). It defines `window.lumen`, `<lumen-icon name="…">`, keeps the theme kit (`<style id="lumen-kit">`) and
// replaces it in place when the look changes, and tells a card's host its height. This function is never called in
// the app: its text is written into the frame's page (frame-doc.ts) with the frame's first state.
export interface FrameInit {
  device: 'computer' | 'phone' | 'fold';
  part: { addonId: string; partId: string; kind: string };
  block?: { text: string; threadId?: string; entryId?: string };
  theme: { mode: 'light' | 'dark'; name: string; tokens: Record<string, string> };
  icons: Record<string, string>;
}

/* eslint-disable */
export function frameMain(init: FrameInit) {
  'use strict';
  const parent_ = window.parent;
  let icons: Record<string, string> = init.icons || {};
  let seq = 0;
  const waiting = new Map<number, { ok: (v: unknown) => void; no: (e: Error) => void }>();
  const handlers: Record<string, ((v: unknown) => void)[]> = { say: [], theme: [], thread: [] };
  // What a peer connection would reach (STUN and TURN) is closed here as the card host does; the policy closes the
  // rest (no fetch, no socket, no frame, no form, no worker).
  for (const k of ['RTCPeerConnection', 'webkitRTCPeerConnection', 'RTCDataChannel']) {
    try {
      Object.defineProperty(window, k, { value: undefined, writable: false, configurable: false });
    } catch (e) {}
  }
  const send = (op: string, args?: unknown): Promise<unknown> =>
    new Promise((ok, no) => {
      const id = ++seq;
      waiting.set(id, { ok, no });
      parent_.postMessage({ lumenAddon: 1, id, op, args: args === undefined ? null : args }, '*');
    });
  const tell = (op: string, args?: unknown) => parent_.postMessage({ lumenAddon: 1, op, args: args === undefined ? null : args }, '*');
  const emit = (k: string, v: unknown) => {
    for (const f of handlers[k] || []) {
      try {
        f(v);
      } catch (e) {
        console.error(e);
      }
    }
  };
  const drawIcons = () => {
    document.querySelectorAll('lumen-icon').forEach((n) => (n as unknown as { draw?: () => void }).draw?.());
  };
  addEventListener('message', (e: MessageEvent) => {
    if (e.source !== parent_) return;
    const d = e.data as { lumenAddon?: number; re?: number; ok?: unknown; error?: string; kit?: string; theme?: FrameInit['theme']; icons?: Record<string, string>; say?: unknown; thread?: unknown } | null;
    if (!d || d.lumenAddon !== 1) return;
    if (typeof d.re === 'number') {
      const w = waiting.get(d.re);
      if (!w) return;
      waiting.delete(d.re);
      if (typeof d.error === 'string') w.no(new Error(d.error));
      else w.ok(d.ok);
      return;
    }
    if (typeof d.kit === 'string') {
      // The theme changed: the kit is replaced where it is (nothing reloads; the add-on keeps its state).
      const st = document.getElementById('lumen-kit');
      if (st) st.textContent = d.kit;
      if (d.icons) {
        icons = d.icons;
        drawIcons();
      }
      if (d.theme) {
        lumen.theme = d.theme;
        emit('theme', d.theme);
      }
      return;
    }
    if ('say' in d) emit('say', d.say);
    if ('thread' in d) emit('thread', d.thread);
  });
  const lumen = {
    device: init.device,
    theme: init.theme,
    part: init.part,
    block: init.block,
    thread: {
      current: () => send('thread.current'),
      read: (id: string) => send('thread.read', { id }),
      open: (id: string) => send('thread.open', { id }),
    },
    threads: { list: (o?: { limit?: number }) => send('threads.list', o || {}) },
    post: (threadId: string, text: string) => send('post', { threadId, text }),
    call: (handler: string, args?: unknown) => send('call', { handler, args: args === undefined ? null : args }),
    fetch: (url: string, init?: { method?: string; headers?: Record<string, string>; body?: string }) => send('fetch', { url, method: init?.method || 'GET', headers: init?.headers || {}, body: init?.body ?? null }),
    storage: {
      get: (key: string) => send('storage', { op: 'get', key }),
      set: (key: string, value: unknown) => send('storage', { op: 'set', key, value }),
      delete: (key: string) => send('storage', { op: 'delete', key }),
      list: () => send('storage', { op: 'list' }),
    },
    pane: { open: (partId: string) => tell('pane.open', { partId }) },
    resize: (height: number) => tell('resize', { height: Number(height) || 0 }),
    notify: (title: string, body?: string) => send('notify', { title: String(title || ''), body: String(body || '') }),
    icon: (name: string) => icons[name] || '',
    on: (k: string, f: (v: unknown) => void) => {
      if (handlers[k] && typeof f === 'function') handlers[k].push(f);
    },
  };
  Object.defineProperty(window, 'lumen', { value: lumen, writable: false, configurable: false });
  // <lumen-icon name="calendar">: the current set's drawing, drawn again when the set changes.
  try {
    class LumenIcon extends HTMLElement {
      static get observedAttributes() {
        return ['name'];
      }
      connectedCallback() {
        this.draw();
      }
      attributeChangedCallback() {
        this.draw();
      }
      draw() {
        const s = icons[this.getAttribute('name') || ''] || '';
        if (this.innerHTML !== s) this.innerHTML = s;
        if (!this.hasAttribute('aria-hidden') && !this.hasAttribute('aria-label')) this.setAttribute('aria-hidden', 'true');
      }
    }
    customElements.define('lumen-icon', LumenIcon);
  } catch (e) {}
  // The page's own height, told to the host (a card takes it up to its limit; a pane fills its room anyway).
  let told = -1;
  const measure = () => {
    const b = document.body;
    if (!b) return;
    let n = 0;
    for (const c of Array.from(b.children)) {
      const r = c.getBoundingClientRect();
      if (r.height || r.width) n = Math.max(n, r.bottom + (parseFloat(getComputedStyle(c).marginBottom) || 0));
    }
    n = Math.ceil(n + window.scrollY + (parseFloat(getComputedStyle(b).paddingBottom) || 0));
    if (n !== told) {
      told = n;
      tell('height', { height: n });
    }
  };
  const start = () => {
    try {
      const o = new ResizeObserver(measure);
      o.observe(document.documentElement);
      if (document.body) o.observe(document.body);
    } catch (e) {}
    measure();
    tell('ready');
  };
  if (document.readyState === 'loading') addEventListener('DOMContentLoaded', start);
  else start();
}
