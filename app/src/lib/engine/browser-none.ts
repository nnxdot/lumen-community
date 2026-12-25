// In the Tauri build this stands in for browser.ts: the app has no MockEngine and no WsEngine.
import type { Picked } from './index';

export function pickBrowser(_search: URLSearchParams, _sets?: unknown): Picked | null {
  return null;
}
