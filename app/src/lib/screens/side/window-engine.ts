// The engine for a thread or a side chat in a window of its own, inside the app (round 9: THREAD-47, PLATFORM-09):
// the same frames as the main window's TauriEngine, carried by the shell over a connection of this window's own
// (window.rs, `own`: window_engine_listen, window_engine_request), so what this window opens and closes never touches
// the main window's.
import { Channel, invoke } from '@tauri-apps/api/core';
import type * as P from '../../protocol/types';
import { FrameTransport } from '../../engine/frames';

type FromShell = { status: 'open' | 'closed' | 'connecting' } | P.ReplyFrame | P.EventFrame;

export class WindowEngine extends FrameTransport {
  private channel = new Channel<FromShell>();
  private listening: Promise<void>;
  constructor() {
    super();
    this.channel.onmessage = (m) => {
      if ('status' in m) this.setStatus(m.status);
      else this.receive(m);
    };
    this.listening = invoke<void>('window_engine_listen', { channel: this.channel });
  }
  protected async send(frame: P.RequestFrame) {
    await this.listening;
    try {
      await invoke<void>('window_engine_request', { id: frame.id, method: frame.method, params: frame.params ?? {} });
      return true;
    } catch {
      return false;
    }
  }
}
