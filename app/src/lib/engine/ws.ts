// For development and the end-to-end checks only: the protocol straight over the engine's WebSocket, picked with
// `?engine=ws&port=<n>&token=<t>`. It is not in the Tauri build (engine/index.ts loads it only outside Tauri).
// Like lumen-client, it says hello with the token itself when it connects and reconnects with a growing pause
// (0.2 s doubling to 5 s); the app's own hello is then an ordinary call.
import type * as P from '../protocol/types';
import { FrameTransport } from './frames';

export class WsEngine extends FrameTransport {
  private ws: WebSocket | null = null;
  private pause = 200;
  private timer: ReturnType<typeof setTimeout> | undefined;

  constructor(
    private port: number,
    private token: string,
  ) {
    super();
    this.open();
  }

  /** A restarted engine has a new port and token (in its engine.json); the checks hand them over. */
  retarget(port: number, token: string) {
    this.port = port;
    this.token = token;
    if (this.status !== 'open') {
      clearTimeout(this.timer);
      this.pause = 200;
      this.open();
    }
  }

  private open() {
    if (this.closedForGood) return;
    const ws = new WebSocket(`ws://127.0.0.1:${this.port}/v1`);
    this.ws = ws;
    let authed = false;
    ws.onopen = () => ws.send(JSON.stringify({ id: 0, method: 'hello', params: { token: this.token, client: { name: 'lumen-next-app-ws', version: '0.1.0' } } }));
    ws.onmessage = (m) => {
      let f: { id?: number; ok?: unknown; err?: unknown };
      try {
        f = JSON.parse(String(m.data));
      } catch {
        return;
      }
      if (!authed) {
        if (f.id === 0 && f.ok) {
          authed = true;
          this.pause = 200;
          this.setStatus('open');
        } else if (f.id === 0) ws.close();
        return;
      }
      this.receive(f);
    };
    ws.onclose = () => {
      if (this.ws !== ws) return;
      this.ws = null;
      this.setStatus(this.closedForGood ? 'closed' : authed || this.status === 'open' ? 'closed' : this.status);
      if (this.closedForGood) return;
      this.timer = setTimeout(() => this.open(), this.pause);
      this.pause = Math.min(this.pause * 2, 5000);
    };
  }

  protected send(frame: P.RequestFrame) {
    const ws = this.ws;
    if (!ws || ws.readyState !== WebSocket.OPEN) return false;
    ws.send(JSON.stringify(frame));
    return true;
  }

  close() {
    super.close();
    clearTimeout(this.timer);
    this.ws?.close();
    this.ws = null;
  }
}
