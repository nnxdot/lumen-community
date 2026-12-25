// Health while Settings is closed (HEALTH.md), loaded by health-gate once the page is idle: this app's crash records
// (an error that reached the page's top), and once per start a notice when Lumen hit an error since Health was last
// open, with See it; and a notice when Repair by itself fixed something, with See. Nothing runs between events.
import { untrack } from 'svelte';
import type { App } from '../../state/app.svelte';
import { WH } from './words-health';
import { appCrashes, markCrashesSeen, placeOf, recordCrash, seenAt, stackOf } from './health-crash';
import { isFarRefusal } from '../../offline/far-error';

let begun = false;
/** Exactly the browser's words for it (Chromium, and so WebView2 on Windows), with or without the full stop. */
export const RO_NOTICE = /^ResizeObserver loop completed with undelivered notifications\.?$/;

function tell(app: App, text: string, act: string) {
  app.say(text, () => app.openSettings('health'), true);
  if (app.toast) app.toast.act = act;
}

export function startHealth(app: App) {
  if (begun) return;
  begun = true;
  window.addEventListener('error', (e) => {
    // Round 11: the browser's notice that a ResizeObserver's callback changed sizes again within one frame is not an
    // error the app threw, so it is no crash. Matched by its exact words; every other error is still recorded.
    if (RO_NOTICE.test(e.message)) return;
    recordCrash(e.message, placeOf(e.filename, e.lineno), stackOf((e.error as Error | undefined)?.stack));
  });
  window.addEventListener('unhandledrejection', (e) => {
    // Round 28 (Sam's 120): the engine saying another computer of the set can't be reached now is a normal state
    // (the device shows as offline in Devices), not a fault of this app: it is neither kept nor told at the next start.
    if (isFarRefusal(e.reason)) return void e.preventDefault();
    const r = e.reason as Error | undefined;
    const at = /\(?([^\s()]+):(\d+):\d+\)?/.exec(String(r?.stack ?? '').split('\n')[1] ?? '');
    recordCrash(r?.message ?? String(e.reason), at ? placeOf(at[1], Number(at[2])) : undefined, stackOf(r?.stack));
  });
  const since = seenAt();
  let told = false;
  const look = async () => {
    if (told || !app.has('health')) return;
    told = true;
    let engine = 0;
    try {
      engine = (await app.engine.call('health.get', {})).crashes.filter((c) => c.at > since).length;
    } catch {
      /* an engine that cannot say */
    }
    if (engine + appCrashes().filter((c) => c.at > since).length > 0) {
      tell(app, WH.crashToast, WH.crashSee);
      markCrashesSeen();
    }
  };
  const off = app.engine.listen((f) => {
    if (f.event === 'health.did') {
      const done = (f.data as { entries: { outcome: string }[] }).entries.filter((e) => e.outcome === 'done').length;
      if (done && app.settingsTab !== 'health') tell(app, WH.didToast(done), WH.didSee);
    }
  });
  void off;
  // Once the engine's state is in.
  $effect.root(() => {
    $effect(() => {
      if (app.info && !told) untrack(() => void look());
    });
  });
}
