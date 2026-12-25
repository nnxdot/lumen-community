// The window's state and its three keys on Windows and Linux (docs/reports/R3-TITLEBAR.md), loaded with the keys.
import { inTauri } from '../engine/in-tauri';

type Key = 'minimize' | 'maximize' | 'close';

/** The window's state and its three keys. In the app, Tauri's own window API; in a browser, a stand-in that writes
 *  down each press (`calls`) and flips maximized, so the checkers can see the keys work. */
class WindowControl {
  maximized = $state(false);
  readonly calls: Key[] = [];
  #off: (() => void) | null = null;
  #users = 0;

  #win() {
    return import('@tauri-apps/api/window').then((m) => m.getCurrentWindow());
  }

  /** Follows the window's maximized state while a page shows the keys. Returns the way to stop. */
  watch(): () => void {
    this.#users++;
    if (this.#users === 1 && inTauri()) {
      let stopped = false;
      void this.#win().then(async (w) => {
        const read = async () => {
          this.maximized = await w.isMaximized().catch(() => this.maximized);
        };
        await read();
        const off = await w.onResized(() => void read());
        if (stopped) off();
        else this.#off = off;
      });
      this.#off = () => (stopped = true);
    }
    return () => {
      if (--this.#users > 0) return;
      this.#off?.();
      this.#off = null;
    };
  }

  press(k: Key) {
    this.calls.push(k);
    if (!inTauri()) {
      if (k === 'maximize') this.maximized = !this.maximized;
      return;
    }
    void this.#win().then((w) => {
      // Close asks the window to close, as the system's own key would: whatever closing does at that moment (the
      // shell decides: into the tray, or quit) happens here too.
      if (k === 'minimize') return w.minimize();
      if (k === 'maximize') return w.toggleMaximize();
      return w.close();
    });
  }
}

export const windowControl = new WindowControl();

// For the checkers: the presses written down and the state, read from outside.
if (typeof window !== 'undefined') (window as unknown as { __lumenWindow: WindowControl }).__lumenWindow = windowControl;
