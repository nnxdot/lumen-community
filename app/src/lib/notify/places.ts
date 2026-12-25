// What a link or a notice that is not about one thread opens (docs/NOTIFY.md, "Links"; round 9, lane push): a place,
// and nothing more. A link never answers, stops or sends anything: the person acts once the place is open.
import type { App } from '../state/app.svelte';
import type { OpenMore } from '../shell/types';
import { offerPrompt } from '../screens/compose/prompt-offer.svelte';
import { WL } from '../words-links';

/** Opens a place. false when `more` names none (the caller opens the thread or the Inbox as before). */
export function openPlace(app: App, threadId: string | null, more: OpenMore | undefined): boolean {
  if (!more) return false;
  if (more.reply && threadId && app.shells.has(threadId)) {
    // A notice's Reply with no words: the thread's conversation, with its message box focused.
    if (app.phone) {
      app.pstack = [];
      app.pushPage(threadId, 'thread');
    } else app.select(threadId, 'thread');
    app.focusComposer++;
    return true;
  }
  switch (more.place) {
    case 'bot': {
      const id = more.bot;
      if (!id || !/^[A-Za-z0-9_-]{1,64}$/.test(id)) return false;
      void import('../bots/open').then(({ openBots }) => openBots(app, id, 'chat'));
      return true;
    }
    case 'thread':
      if (threadId && !app.shells.has(threadId)) app.warn(WL.noThread);
      return false;
    case 'inbox':
      return false;
    case 'prompt':
      offerPrompt(app, more.link ?? '');
      return true;
    case 'new': {
      if (app.phone) app.pstack = [];
      app.startNew();
      if (more.project) {
        if (app.project(more.project)) app.pickProject(more.project);
        else app.warn(WL.noProject);
      }
      return true;
    }
    case 'pair':
      // A computer is not paired by a link; a phone already paired keeps its computer. (A phone that is not paired is
      // shown the link on its Connect screen, before any App: routes/+page.svelte.)
      app.warn(app.client ? WL.pairedAlready(app.machineName || 'its computer') : WL.pairHere);
      return true;
    // Round 19 (addons-phone): a share from another app opens the share sheet; nothing is sent by it.
    case 'share':
      if (!app.client && app.layout === 'computer') {
        void import('../screens/compose/desktop-share.svelte').then(m => m.takeDesktopShare(app)).catch(() => app.warn('Could not open the share.'));
        return true;
      }
      void import('../addons-phone/share.svelte').then((m) => m.openShare(app));
      return true;
    case 'settings':
      if (more.tab === 'agents' && more.agent && /^[A-Za-z0-9_-]{1,64}$/.test(more.agent)) {
        void import('../state/agent-jobs.svelte').then((m) => m.openAgentFix(app, more.agent!, 'signIn'));
      } else app.openSettings(more.tab === 'agents' ? 'agents' : 'account');
      return true;
    default:
      return false;
  }
}
