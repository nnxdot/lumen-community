// Every key on a computer (UI-RULES.md section 14). Nothing a key causes moves. Single letters do nothing while
// typing or reading. Thread actions use Control+Shift even on Mac (Command+Shift+digits
// belongs to screenshots). The regular app modifier stays Command on Mac.
import type { App } from './state/app.svelte';
import { CommandMenu } from './state/lazy.svelte';
import { menuTyped } from './state/menuTyped.svelte';
import { toggleTerminal } from './terminal/pane.svelte';
import { picked, pickKey, targets } from './state/pick.svelte';
import { goToFile } from './screens/files/open.svelte';
import { toggleList } from './screens/list-side.svelte';
import { limitKey } from './screens/cards/limit';

export function installKeys(app: App) {
  // A click can leave a row or approval button focused. After unhandled text,
  // the next space or return belongs to the sentence. Catch it before the
  // control handles it, but leave deliberate activation after Tab/click alone.
  let stray: EventTarget | null = null;
  const reset = () => { stray = null; };
  const guardActivation = (e: KeyboardEvent) => {
    if (!stray || e.key === 'Shift') return;
    if (stray !== e.target || e.metaKey || e.altKey || e.ctrlKey) return reset();
    if (e.key === ' ' || e.key === 'Enter') {
      e.preventDefault();
      e.stopPropagation();
    } else if (e.key !== 'Backspace' && e.key !== 'Delete') reset();
  };
  const onKey = (e: KeyboardEvent) => {
    const t = e.target as HTMLElement | null;
    if (e.isComposing || e.keyCode === 229) return;
    const typing = !!t && (t.isContentEditable || !!t.closest('textarea, input, select, [role=textbox], [role=combobox]'));
    const mod = app.os === 'mac' ? e.metaKey : e.ctrlKey;
    app.input(true);
    // Ctrl ` shows and hides the selected thread's terminal, on a Mac too (Control, not Command), from anywhere.
    if (e.ctrlKey && !e.metaKey && !e.altKey && e.code === 'Backquote') {
      if (app.layout === 'computer' && app.has('terminal')) {
        e.preventDefault();
        toggleTerminal(app);
      }
      return;
    }
    // Inside a terminal its keys are the shell's (Esc, Ctrl K…); on a Mac the ⌘ keys stay the app's.
    if (t?.closest('.xterm') && !(app.os === 'mac' && e.metaKey)) return;
    // Ctrl K, and Ctrl T beside it (the owner's fault 4), open search and the commands; again closes it. Kept from the
    // web view, which has nothing of its own on either.
    if (mod && !e.altKey && !e.shiftKey && (e.key.toLowerCase() === 'k' || e.key.toLowerCase() === 't')) {
      e.preventDefault();
      void CommandMenu.get();
      menuTyped.text = '';
      app.menu = !app.menu;
      return;
    }
    // Ctrl N (⌘N on a Mac) opens New thread over what is on screen (POLISH.md 62), from anywhere on a computer, a
    // field included; the web view's own new window never opens (guard.ts).
    if (mod && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'n' && app.layout === 'computer') {
      e.preventDefault();
      app.startNew();
      return;
    }
    // Round 10: Ctrl / (⌘/ on a Mac) opens Settings on its Keys page, the one list of every key, from anywhere on a
    // computer, a field or a dialog included.
    if (mod && !e.altKey && (e.key === '/' || e.code === 'Slash') && app.layout === 'computer') {
      e.preventDefault();
      app.openSettings('keys');
      return;
    }
    // Round 11: Ctrl B or Ctrl \ (⌘B or ⌘\ on a Mac) hides and shows the thread list, from anywhere on a computer, a
    // field included (neither was taken; a terminal keeps them, above).
    if (mod && !e.altKey && !e.shiftKey && (e.code === 'KeyB' || e.code === 'Backslash' || e.key === '\\') && app.layout === 'computer' && !app.menu && !t?.closest('[role=menu], [role=dialog], [role=alertdialog]')) {
      e.preventDefault();
      toggleList(app);
      return;
    }
    // Ctrl P (⌘P on a Mac): Go to File in the thread on screen (PANELS-05), a field included.
    if (mod && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'p' && !app.menu && goToFile(app)) return void e.preventDefault();
    // Ctrl A outside a field selects the conversation on screen, and nothing else (the owner's fault 1): the chrome is
    // not text. Inside a field it is the field's own; over a menu or a dialog it selects nothing.
    if (mod && !e.altKey && !e.shiftKey && e.key.toLowerCase() === 'a' && !typing) {
      e.preventDefault();
      selectConversation(t);
      return;
    }
    // A letter typed while the menu is open but before its search box has focus goes into the search, not nowhere.
    if (app.menu && !typing && !mod && !e.altKey && e.key.length === 1 && !e.defaultPrevented && !t?.closest('[role=dialog]')) {
      e.preventDefault();
      menuTyped.text += e.key;
      return;
    }
    if (app.menu || e.defaultPrevented) return;
    // A phone and a Fold are for a finger: only Esc (Back) works there, as the system's Back does.
    if (app.layout !== 'computer') {
      if (e.key === 'Escape' && !t?.closest('[role=menu], [role=dialog], [role=alertdialog]')) {
        if (typing) t!.blur();
        else if (app.depth) history.back();
      }
      return;
    }
    // Inside an open menu or dialog, Bits UI owns the keys.
    if (t?.closest('[role=menu], [role=dialog], [role=alertdialog]')) return;
    // In Settings the list's keys would act on a thread out of sight: only Esc (and the command menu) work there.
    if (app.settingsTab && !typing && e.key !== 'Escape') return;
    if (typing) {
      if (e.key === 'Escape') {
        e.preventDefault();
        t!.blur();
      }
      return;
    }
    if (mod && !e.altKey && e.key.toLowerCase() === 'o') {
      e.preventDefault();
      app.openThread();
      return;
    }
    // Never infer intent from focus being outside the composer. In particular,
    // a stray letter must not approve a request or act on an entire selection.
    if (e.metaKey || e.altKey) return;
    if (e.ctrlKey) {
      if (!e.shiftKey || e.repeat) return;
      // A side chat, split column or New Thread owns its own controls. The
      // window's selection can still have a different approval pending.
      if (app.newOpen || t?.closest('.sdw, .sbc')) return;
      // Shift+1 can report "!" on US keyboards. Keep the numbered choices.
      const k = /^Digit[1-9]$/.test(e.code) ? e.code.slice(5) : e.key.toLowerCase();
      if (k === 'm' || k === 'l') {
        if (!app.review?.onKey?.(k)) return;
      } else if (k === 'x') {
        if (!pickKey(app, k, false)) return;
      } else if (k === 'e') {
        if (picked.size > 1) {
          const ids = targets(app);
          void import('./filing/actions').then(m => m.doneAll(app, ids));
        } else void app.markDone();
      } else if (k === 'a') {
        if (app.decisionKind() === 'question') void app.answer();
        else void app.allow();
      } else if (k === 'd') void app.deny();
      else if (k === 'y') { if (!limitKey(app)) void app.retry(); }
      else if (/^[1-9]$/.test(k)) app.pick(Number(k) - 1);
      else return;
      e.preventDefault();
      return;
    }
    const k = e.key;
    if (k.length === 1) {
      if (k !== ' ' && t?.matches('button, [role=button], [role=option]')) stray = t;
      return;
    }
    if (k !== 'ArrowUp' && k !== 'ArrowDown' && k !== 'Escape' && k !== 'Enter') return;
    if (!e.shiftKey && app.review?.onKey?.(k)) return void e.preventDefault();
    const s = app.sel ? app.shells.get(app.sel) : undefined;
    const act: Record<string, () => unknown> = {
      ArrowDown: () => app.move(1),
      ArrowUp: () => app.move(-1),
      Escape: () => app.back(),
      Enter: () => {
        if (t && t !== document.body && t.matches('button, a, [role=option], [role=radio], [role=checkbox], [role=tab]') && !t.matches('.ir')) return 'native';
        if (s) app.openThread();
      },
    };
    // Shift+arrows extend a selection. Escape clears it.
    if (pickKey(app, k, e.shiftKey)) return void e.preventDefault();
    const f = act[k];
    if (!f) return;
    if (f() === 'native') return;
    e.preventDefault();
  };
  window.addEventListener('keydown', guardActivation, true);
  window.addEventListener('pointerdown', reset, true);
  window.addEventListener('focusin', reset, true);
  window.addEventListener('keydown', onKey);
  return () => {
    window.removeEventListener('keydown', guardActivation, true);
    window.removeEventListener('pointerdown', reset, true);
    window.removeEventListener('focusin', reset, true);
    window.removeEventListener('keydown', onKey);
  };
}

/** Selects the conversation on screen, or clears the selection when there is none (or a menu or a dialog is over it). */
export function selectConversation(from: Element | null) {
  const sel = getSelection();
  if (!sel) return;
  sel.removeAllRanges();
  if (from?.closest('[role=menu], [role=dialog], [role=alertdialog]')) return;
  const conv = [...document.querySelectorAll<HTMLElement>('.conv .in')].find((x) => x.getClientRects().length);
  if (!conv) return;
  const r = document.createRange();
  r.selectNodeContents(conv);
  sel.addRange(r);
}
