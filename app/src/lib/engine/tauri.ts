// The engine inside the Tauri app: the protocol's frames carried by the shell, which holds the connection to
// lumen-engine through lumen-client (and starts the bundled engine when none is running).
//
// One command, `engine_request`, hands the shell a request with this side's id; its reply does not come back as
// the command's answer but on the same Tauri Channel as the events, so replies and events arrive in the order
// the engine sent them (a reply always before the events it caused). The channel also carries the connection's
// status, `{"status": …}`: on a computer `open` or `closed`; on a phone (a client, REMOTE.md) also `unpaired` (not
// paired with a computer), `connecting`, `unreachable` (paired, the computer does not answer) and `removed` (the
// computer refused this device: the pairing is forgotten). Native thread frames carry incremental edits alongside the original JSON.
// Tauri's API loads when a TauriEngine is made, which is only inside the app (lane fix2): a browser's first script
// carries none of it.
import { invoke } from '../shell/invoke';
import type * as P from '../protocol/types';
import { FrameTransport } from './frames';
import { noteEvent } from '../shell';
import { reached, type Route } from '../phone/route.svelte';

type ShellStatus = 'open' | 'closed' | 'connecting' | 'unpaired' | 'unreachable' | 'removed';
type FromShell = { bridgeAck: number } | { bridgeResync: true } | { status: ShellStatus } | { route: Route } | P.ReplyFrame | P.EventFrame;

export class TauriEngine extends FrameTransport {
  private listening: Promise<void>;

  private channelId = 0;
  private interrupted?: number;
  private retry?: ReturnType<typeof setTimeout>;

  constructor() {
    super();
    this.listening = this.attach(false);
    this.watchStream(() => {
      clearTimeout(this.retry);
      this.listening = this.attach(false);
    });
  }

  private attach(recover: boolean) {
    const id = ++this.channelId;
    return import('@tauri-apps/api/core').then(({ Channel }) => {
      if (id !== this.channelId || this.closedForGood) return;
      const channel = new Channel<FromShell | P.EventFrame[]>();
      channel.onmessage = (m) => {
        if (id !== this.channelId || this.closedForGood) return;
        // Already queued list and streaming changes share one Svelte update. Each still reaches every listener in order.
        if (Array.isArray(m)) {
          for (const frame of m) {
            noteEvent(frame.event);
            this.receive(frame);
          }
        } else if ('bridgeAck' in m) {
          void invoke<void>('engine_ack', { token: m.bridgeAck }).catch(() => {});
        } else if ('bridgeResync' in m) {
          // The shell stopped queuing data while this window was busy. Reopen
          // the stream and sync once, without resending outstanding writes.
          this.setStatus('closed');
          this.listening = this.attach(true);
        } else if ('status' in m) {
          this.stalled = false;
          if (m.status === 'removed' || m.status === 'unpaired') this.interrupted = undefined;
          if (m.status === 'open' && this.interrupted !== undefined) {
            const seconds = Math.max(0, Math.round((Date.now() - this.interrupted) / 1000));
            this.interrupted = undefined;
            void import('../recover/log').then(({ noteRecovered }) =>
              noteRecovered(`Live updates reconnected ${seconds} s after two unanswered checks.`),
            ).catch(() => {});
          }
          this.setStatus(m.status);
        } else if ('route' in m) reached.route = m.route;
        else {
          if ('event' in m) noteEvent(m.event);
          this.receive(m);
        }
      };
      return invoke<void>('engine_listen', { channel, recover, receipts: true });
    }).catch(() => {
      if (id !== this.channelId || this.closedForGood) return;
      this.retry = setTimeout(() => { this.listening = this.attach(recover); }, 3000);
    });
  }

  protected override stoppedAnswering() {
    this.interrupted ??= Date.now();
    super.stoppedAnswering();
    clearTimeout(this.retry);
    // A lost ordered IPC frame can also block every later delivery. Replace
    // the channel as well as the connection, then let open trigger a full sync.
    this.listening = this.attach(true);
  }

  override close() {
    clearTimeout(this.retry);
    super.close();
  }

  /** Try again now (the page that says the computer cannot be reached). The shell does nothing on a computer. */
  reconnect() {
    void invoke<void>('shell_retry').catch(() => {});
  }

  protected async send(frame: P.RequestFrame) {
    const id = this.channelId;
    try {
      await this.listening;
      if (id !== this.channelId || !this.pending(frame.id)) return false;
      await invoke<void>('engine_request', { id: frame.id, method: frame.method, params: frame.params ?? {} });
      return true;
    } catch {
      return false;
    }
  }
}

export { inTauri } from './in-tauri';
