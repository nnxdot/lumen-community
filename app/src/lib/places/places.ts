// Shared by the desktop strip, shortcuts and command menu.
import { switchPlace } from '../motion/places';
import type { App } from '../state/app.svelte';
import { openBots } from '../bots/open';
import { W } from '../words';
import { SCHEDULES } from '../schedules/store.svelte';
import { SPENDING } from '../screens/spend/store.svelte';
import { WPL } from './words-places';

export type PlaceId = 'inbox' | 'review' | 'bots' | 'schedules' | 'spend';
export interface Place {
  id: PlaceId;
  name: string;
  icon: string;
  /** The count the place shows, 0 for none; and what it means, for its tooltip. */
  n: number;
  means: string;
  tone: 'need' | 'chg';
}

export function placesOf(app: App): Place[] {
  const out: Place[] = [
    { id: 'inbox', name: W.inbox, icon: 'inbox', n: app.unreadCount, means: WPL.unread(app.unreadCount), tone: 'need' },
    { id: 'review', name: W.review, icon: 'git-pull-request', n: app.reviewCount, means: WPL.ready(app.reviewCount), tone: 'chg' },
  ];
  if (app.guest) return out.slice(0, 1);
  if (app.has('bots')) out.push({ id: 'bots', name: WPL.bots, icon: 'bot', n: 0, means: '', tone: 'need' });
  if (app.has('schedules')) out.push({ id: 'schedules', name: SCHEDULES, icon: 'calendar-clock', n: app.schedules.looks, means: WPL.looks(app.schedules.looks), tone: 'need' });
  if (app.has('spend')) out.push({ id: 'spend', name: SPENDING, icon: 'chart-no-axes-column', n: 0, means: '', tone: 'need' });
  return out;
}

/** The place on screen: Bots is a view of its own; the Repository place (git) belongs to the place it was opened from. */
export function placeNow(app: App): PlaceId {
  if (app.view === 'bots') return 'bots';
  return app.nav === 'machines' || app.nav === 'threads' ? 'inbox' : app.nav;
}

/** The key that reaches each place, by its fixed position: Inbox 1 to Spending 6, whatever the engine offers. */
export const PLACE_KEY: Record<PlaceId, string> = { inbox: '1', review: '3', bots: '4', schedules: '5', spend: '6' };

export const placeKey = (id: PlaceId) => PLACE_KEY[id];
export function placeOfKey(key: string): PlaceId | null {
  if (key === '1') return 'inbox';
  const id = (Object.keys(PLACE_KEY) as PlaceId[]).find((p) => PLACE_KEY[p] === key);
  return id ?? null;
}

export function goTo(app: App, id: PlaceId) {
  void switchPlace(app, id, () => {
    app.settingsTab = null;
    app.menu = false;
    if (id === 'bots') return openBots(app);
    if (app.view === 'bots' || app.view === 'git') app.view = 'item';
    app.setNav(id);
  });
}
