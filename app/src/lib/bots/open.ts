// Opens the Bots page (docs/BOTS.md): the middle column and the detail on a computer, the left and right pages on a
// Fold, a tab of its own on a phone (round 9). Small, so the sidebar's key, the tab bar and the rail can carry it in
// the first script; the page itself loads when first opened.
import type { App } from '../state/app.svelte';
import { BotsPage } from '../state/lazy.svelte';

export function openBots(app: App, botId?: string, tab?: 'chat' | 'activity' | 'settings') {
  app.release();
  app.settingsTab = null;
  app.menu = false;
  app.sideOverlay = false;
  app.sheet = null;
  // Round 26 (Sam's 47): Bots shows instead of New thread (her words stay a draft).
  app.newOpen = false;
  app.view = 'bots';
  void BotsPage.get();
  if (botId) void import('./bots.svelte').then(({ bots }) => bots(app).open(botId, tab ?? 'chat'));
}

/** Leaves Bots for another place of the tab bar or the rail: on a phone, to that place's own list, so a thread that
 *  was open under Bots (Bots opened from a bot's note) is closed as Back would. */
export function leaveBots(app: App) {
  if (app.view !== 'bots') return;
  app.view = 'item';
  if (app.layout === 'phone') while (app.pstack.length) app.popPage();
}

/** A phone's way back to Bots: a thread opened from a bot's conversation comes back to it when its page is popped. */
export const backToBots = { armed: false };

/** One of the person's threads opened from Bots: a page on a phone (Back comes back here), the selection elsewhere. */
export function openFromBots(app: App, id: string, view: 'item' | 'thread' = 'item') {
  if (!app.shells.get(id)) return;
  if (app.layout === 'phone') {
    backToBots.armed = app.view === 'bots';
    app.pushPage(id, view);
  } else app.select(id, view);
}

/** Round 18 (lane shell, Sam's 01): New bot from the place's own + (the Fold's strip, a phone's tab bar), the one +
 *  on Bots, as the computer's place bar has it. The bots' code comes with the page; this only asks for it. */
export function newBot(app: App) {
  void import('./bots.svelte').then(({ bots }) => {
    const b = bots(app);
    b.endSearch();
    b.open(null);
    b.making = true;
  });
}
