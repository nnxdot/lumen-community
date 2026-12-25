// What round 9's Settings does while Settings is closed, loaded once the app has its engine (Host.svelte, one line):
// plan limit alerts as the usage changes (SHELL-18), and What's New once per edition (SHELL-42). Hide personal info
// starts earlier, before the first content (startHide). Both of the first two speak only in the real app (the shell's
// window): in a browser, a checker's page or the demo they keep still, unless the page asks for them by name
// (?limits=1, ?whatsnew=1), so the app's other checks never meet a toast or a dialog they did not make.
import { mount, untrack } from 'svelte';
import type { App } from '../../state/app.svelte';
import { inTauri } from '../../engine/in-tauri';
import { resetsIn } from '../../words';
import { model as modelName } from '../../words-usage';
import { hideNow, limitsNow } from './prefs-r9';
import { check, type Crossing, type Told } from './limit-alerts';
import { W9, WHATS_NEW_EDITION } from './words-r9';
import { markWhatsNewSeen, r9, whatsNewSeen } from './r9-state.svelte';
import R9Host from './R9Host.svelte';

/** Before the first content: the masker, when Hide personal info is on. */
export function startHide() {
  if (hideNow()) void import('./privacy-mask').then((m) => m.startMask());
}

const asked = (k: string) => typeof location !== 'undefined' && new URLSearchParams(location.search).get(k) === '1';

/** r9-gate's: the masker at once, then, once the engine's state is in, the limits' watch and What's
 *  New; and the place What's New and Snake draw in (R9Host.svelte, mounted on the page's body with the app). */
let hosted = false;
/** Where What's New, Licences and Snake draw: mounted once, by the start or by the first part that opens one. */
export function ensureHost(app: App) {
  if (hosted) return;
  hosted = true;
  mount(R9Host, { target: document.body, props: { app } });
}
/** The command menu's What's New. */
export function openWhatsNew(app: App) {
  ensureHost(app);
  r9.whatsNew = true;
}
export function startR9(app: App) {
  startHide();
  ensureHost(app);
  let begun = false;
  $effect.root(() => {
    $effect(() => {
      if (begun || !app.info) return;
      begun = true;
      untrack(() => {
        if ((inTauri() || asked('limits')) && !app.demo) watchLimits(app);
        if ((inTauri() || asked('whatsnew')) && !app.demo) whatsNewOnce(app);
      });
    });
  });
}

// ---------- plan limit alerts ----------
function watchLimits(app: App) {
  let waiting: string[] = [];
  const keyOf = () => `lumen.limitsTold.${app.machines.find((m) => m.self)?.id ?? app.machineName ?? 'here'}`;
  const read = (): Record<string, Told> => {
    try {
      return JSON.parse(localStorage.getItem(keyOf()) ?? '{}');
    } catch {
      return {};
    }
  };
  const write = (t: Record<string, Told>) => {
    try {
      const s = JSON.stringify(t);
      if (s !== localStorage.getItem(keyOf())) localStorage.setItem(keyOf(), s);
    } catch {
      /* no storage: said again next time */
    }
  };
  const words = (c: Crossing) => {
    const win = W9.limitWins[c.name] ?? c.name;
    const r = resetsIn(c.resetsAt);
    return W9.limitSay(app.agentName(c.agentId), Math.floor(c.usedPct), c.model ? `${win} ${modelName(c.model)}` : win) + (r ? W9.limitResets(r) : '');
  };
  // A notice that came while the window was hidden waits until it shows (an event, never a timer).
  const shown = () => {
    if (document.hidden || !waiting.length) return;
    app.say(waiting.join(' '), undefined, true);
    waiting = [];
  };
  document.addEventListener('visibilitychange', shown);
  const off = $effect.root(() => {
    $effect(() => {
      const usage = app.usage;
      untrack(() => {
        if (!usage.length) return;
        const { say, keep } = check(read(), usage, Date.now(), limitsNow());
        write(keep);
        if (!say.length) return;
        waiting.push(...say.map(words));
        shown();
      });
    });
  });
  return () => {
    off();
    document.removeEventListener('visibilitychange', shown);
  };
}

// ---------- What's New, once per edition ----------
/** Someone who has used Lumen (a project or a thread) sees it once; someone opening it for the first time has missed
 *  nothing, so it is marked seen for them (as in Lumen, where a device not yet paired skipped it). */
function whatsNewOnce(app: App) {
  if (whatsNewSeen() >= WHATS_NEW_EDITION) return;
  if (!app.projects.length && !app.all.length) return markWhatsNewSeen();
  r9.whatsNew = true;
}
