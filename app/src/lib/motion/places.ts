import { tick } from 'svelte';
import type { App } from '../state/app.svelte';
import { BotsPage, ReviewPane, SchedulesPage, SchedulesPlace, SpendPage, SpendPlace } from '../state/lazy.svelte';
import { effects } from '../effects.svelte';
import './places.css';

const order = ['inbox','review','bots','schedules','spend','machines'];
const requests = new WeakMap<App,number>();
const active = '.pl-strip > .k.on, .tcap > .k.on, .z14 .zk > .k.on';
let flight: { pill: HTMLElement; stop: () => void } | undefined;
const easing = 'cubic-bezier(.2,.75,.22,1)';

// Resolve the destination chunk and styles before leaving the current place.
// A second tap supersedes a slow import, including when the user taps back.
export async function switchPlace(app: App, id: string, show: () => void) {
  if (typeof document === 'undefined') return show();
  const request = (requests.get(app) ?? 0) + 1;
  requests.set(app,request);
  const layout = app.layout, pc = layout === 'computer';
  const from = app.view === 'bots' ? 'bots' : app.nav;
  const layer = app.view, settings = app.settingsTab;
  const page = id === 'bots' ? BotsPage : id === 'schedules' ? (pc ? SchedulesPlace : SchedulesPage)
    : id === 'spend' ? (pc ? SpendPlace : SpendPage) : id === 'review' && pc && !app.has('review-board') ? ReviewPane : null;
  try {
    if (id === 'review' && app.has('review-board')) {
      await Promise.all([
        import('../screens/review/ReviewPage.svelte'),
        pc ? import('../screens/review/ReviewSide.svelte') : null,
        layout === 'fold' ? import('../screens/review/ReviewOverview.svelte') : null,
      ]);
    }
    if (page && !page.c) await page.get();
    if (id === 'machines' && !pc) await (await import('../phone/lazy-phone.svelte')).PMachines.get();
  } catch (err) { if (requests.get(app) === request) app.fail(err); return; }
  if (requests.get(app) !== request || app.layout !== layout || app.view !== layer || (app.view !== 'bots' && app.nav !== from) || settings !== app.settingsTab) return;
  const moving = typeof Element.prototype.animate === 'function' && effects.moves && from !== id && !matchMedia('(prefers-reduced-motion: reduce)').matches;
  const origin = flight?.pill.isConnected ? flight.pill : document.querySelector(active);
  const before = moving && origin?.getBoundingClientRect();
  flight?.stop();
  show();
  if (!moving) return;
  await tick();
  if (requests.get(app) !== request) return;
  const book = ['book','table'].includes(document.documentElement.dataset.posture ?? '');
  const duration = pc ? 190 : book ? 240 : 220;
  const dissolve = document.documentElement.dataset.lookMotion === 'dissolve';
  const dx = dissolve ? 0 : (pc ? 8 : 12) * Math.sign(order.indexOf(id) - order.indexOf(from));
  const targets = pc ? '.win .rows, .win > .det, .win .s26scroll, .win .schcol, .win .schdetail' :
    layout === 'fold' ? '.fd .flcol,.fd > .half.r > :not(.z14)' : '.ph > .page > :not(.tabbar,.pnav,.ptabs,.scope39)';
  for (const node of document.querySelectorAll<HTMLElement>(targets)) {
    for (const a of node.getAnimations()) if (a.id === 'place39') a.cancel();
    node.animate([{opacity:.52,translate:dx+'px'},{opacity:1,translate:'0px'}],{duration,easing,id:'place39'});
  }
  const tab = document.querySelector<HTMLElement>(active);
  if (!before || !tab || dissolve) return;
  const after = tab.getBoundingClientRect();
  if (!before.width || !after.width) return;
  // Keep the highlight under the icons and inside the strip's own stacking
  // context. On a second tap start at its actual in-flight position.
  const style = getComputedStyle(tab);
  const pill = document.createElement('span');
  pill.setAttribute('aria-hidden', 'true');
  pill.className = 'tab-slide39';
  pill.style.backgroundColor = style.backgroundColor;
  pill.style.backgroundImage = style.backgroundImage;
  tab.dataset.travelling = '';
  tab.append(pill);
  const anim = pill.animate([
    { transform: `translate(${before.x - after.x}px, ${before.y - after.y}px) scaleX(${before.width / after.width})` },
    { transform: 'none' },
  ], { duration, easing });
  const stop = () => {
    if (flight?.pill !== pill) return;
    flight = undefined;
    anim.cancel();
    pill.remove();
    delete tab.dataset.travelling;
  };
  flight = { pill, stop };
  anim.finished.then(stop, stop);
}
