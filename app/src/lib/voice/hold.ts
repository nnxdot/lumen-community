// Only the main window accepts the opt-in OS shortcut. Ignore ambiguous
// targets, hidden composers and dialogs. Never insert into another app.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';

export const shortcuts = ['', 'Alt+Shift+D', 'Alt+Shift+V', 'Control+Shift+Space'];
const targets = new Map<HTMLTextAreaElement, () => (() => void) | undefined>();
let release: (() => void) | undefined;
let timeout: ReturnType<typeof setTimeout>;
let listening: Promise<() => void> | undefined;

export function target(field: HTMLTextAreaElement, start: () => (() => void) | undefined) {
  targets.set(field, start);
  return () => { targets.delete(field); };
}

function up() {
  clearTimeout(timeout);
  release?.();
  release = undefined;
}

export function canHold(os: string) {
  return (os === 'windows' || os === 'mac') && '__TAURI_INTERNALS__' in window && getCurrentWindow().label === 'main';
}

export async function shortcut(key: string) {
  if (!shortcuts.includes(key)) throw new Error();
  up();
  listening ??= listen<boolean>('dictation-hold', ({ payload }) => {
    if (!payload) return up();
    if (release || document.hidden || document.querySelector('dialog[open], [role="dialog"][aria-modal="true"]')) return;
    const active = document.activeElement;
    const fields = [...targets.keys()].filter((f) => f.isConnected && !f.disabled && !f.readOnly && f.getClientRects().length && !f.closest('[inert], [aria-hidden="true"]'));
    const field = fields.find((f) => f === active) ?? (fields.length === 1 && active === document.body ? fields[0] : null);
    if (!field) return;
    release = targets.get(field)?.();
    if (release) {
      timeout = setTimeout(up, 60_000); // lost key-up must never leave a hot mic
    }
  });
  try {
    await listening;
  } catch (e) {
    listening = undefined;
    throw e;
  }
  await invoke('dictation_shortcut', { key });
  window.addEventListener('blur', up);
  window.addEventListener('pagehide', up);
}
