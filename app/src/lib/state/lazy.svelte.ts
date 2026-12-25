// The parts that load when first needed: the thread (with the Markdown renderer), the review (with the diff view)
// and the command menu. After the first paint they are fetched while the page is idle, so opening one is instant.
import type { Component } from 'svelte';
// The phone's and Devices' stylesheets, as files of their own: a computer's first page carries only their names.
// (Imported as CSS, SvelteKit would add them to the first page, since it adds the CSS of what a page may import later.)
import phoneCss from '../phone/phone.css?url';
// Lane A's phone and Fold lists (POLISH.md 23 and the rest of the lists' polish there).
import plistsCss from '../phone/plists.css?url';
// Round 14 (reports/R14-PHONE.md): the phone and the Fold, last of their stylesheets.
import phone14Css from '../phone/r14.css?url';
import phoneSolarCss from '../phone/solar.css?url';
// Round 9's first open, Connect, Can't reach and Machines on a phone and a Fold (reports/R9-FIRSTRUN.md).
import firstrunCss from '../phone/firstrun.css?url';
// Round 9: a thread on a computer that can't be reached (the notice in its head, Send's reason under the box).
import farNoteCss from '../devices/far-note.css?url';
import offlineCss from '../offline/offline.css?url';
// Round 2's screens (PROTOCOL-2.md) have a stylesheet of their own, loaded with them.
import workCss from '../screens/work.css?url';
// A thread's polish (Next/docs/reports/R4-THREAD.md): with the thread, the review and a phone's or a Fold's layout.
import threadCss from '../screens/thread.css?url';
// Settings (SETTINGS.md): its own stylesheet, loaded with it.
import settingsCss from '../screens/settings/settings.css?url';
// The composer and New thread as a pop-up (POLISH.md 62, 63): their own stylesheet, with every screen that holds one.
import composeCss from '../screens/compose/compose.css?url';
// Round 5's cards in Settings (Agents, Projects, Devices with its pairing, About): with Settings.
import cardsCss from '../screens/settings/cards.css?url';
// The first open's parts: shown once in an install's life, so not in the first script.
import firstCss from '../screens/first/first.css?url';
// The polish kit's gallery (?kit=1).
import kitCss from '../screens/kit.css?url';
// Lumen's own right-click menu (POLISH.md 64).
import ctxCss from '../context/context.css?url';
// Lumi and bots (BOTS.md): the page with its own stylesheet and the thread's, loaded when Bots first opens.
import botsCss from '../bots/bots.css?url';
// Round 13: the redrawn bot views (the head and tabs, Activity, Settings in sections, New bot).
import bots13Css from '../bots/r13.css?url';
// Round 14, lane desk: the Bots page's polish (the pause key, the chat read as a thread).
import bots14Css from '../bots/r14.css?url';
// Usage's full view (POLISH.md 65, round 5 lane p4), loaded when first opened.
import usageViewCss from '../screens/usage-view.css?url';
// Schedules (SCHEDULES.md): their own stylesheet, loaded with them.
import schedCss from '../schedules/schedules.css?url';
// Round 9's review: the files column, Split, revert and stage (R9-REVIEW.md), with the review.
import reviewCss from '../screens/review.css?url';
// Spending, a thread's usage and the budgets (PROTOCOL-2.md, round 9 lane spend), loaded with them.
import spendCss from '../screens/spend/spend.css?url';
import spendLineCss from '../screens/spend/spend-line.css?url';
// Round 13: This month redrawn, its chart, ranked rows and limits.
import spend13Css from '../screens/spend/spend-r13.css?url';
// GITHUB.md (round 9, lane github): the Repository place, with the review's diff styles and its own.
import gitCss from '../screens/git/git.css?url';
// PROJECTS.md: Add a project, scripts and the Run key, Always Allowed (lane projects).
import projectsCss from '../projects/projects.css?url';

import { afterFirstFrame } from '../theme/after-first';

type Loader = () => Promise<{ default: Component<any> }>;
class Lazy {
  c = $state.raw<Component<any> | null>(null);
  private p: Promise<void> | null = null;
  constructor(private load: Loader) {}
  get() {
    this.p ??= this.load().then((m) => {
      this.c = m.default;
    });
    return this.p;
  }
}
export const CommandMenu = new Lazy(() => import('../screens/CommandMenu.svelte'));
/** Round 17, lane fix: a menu's pop-up (ui/MenuPop.svelte), right after the first screen is drawn (so never in the
 *  middle of a gesture), or sooner when a menu is pointed at, focused or opened. */
export const MenuPop = new Lazy(() => import('../ui/MenuPop.svelte'));
if (typeof window !== 'undefined') afterFirstFrame(() => void MenuPop.get());
// The phone's and the Fold's layouts, a phone's Connect screen and its page for a computer it cannot reach, and the
// computer's Devices screen: none of them is in the computer's first script.
const sheets = new Map<string, Promise<void>>();
/** A stylesheet added once; the code waits for it, so nothing is drawn before its styles. */
function sheet(href: string) {
  let p = sheets.get(href);
  if (!p) {
    p = new Promise<void>((ok) => {
      const l = document.createElement('link');
      l.rel = 'stylesheet';
      l.href = href;
      l.onload = l.onerror = () => ok();
      document.head.append(l);
    });
    sheets.set(href, p);
  }
  return p;
}
const withCss = (href: string | string[], load: Loader): Loader => () => Promise.all([load(), ...[href].flat().map(sheet)]).then(([m]) => m as { default: Component<any> });
export const ThreadPane = new Lazy(withCss([workCss, threadCss, composeCss, farNoteCss, offlineCss], () => import('../screens/ThreadPane.svelte')));
export const ReviewPane = new Lazy(withCss([workCss, threadCss, composeCss, reviewCss, gitCss], () => import('../screens/ReviewPane.svelte')));
// A question's and a failure's detail on a computer (with the cards' questions, secrets and a failure's fix keys,
// round 9 lane cards): loaded when one is first shown, and while the page is idle (lane fix: the first script's cap).
/** GitHub on the computer in Settings → Devices (GITHUB.md, PANELS-24): its sign-in from a device. */
export const GitHubRow = new Lazy(withCss(gitCss, () => import('../screens/git/GithubRow.svelte')));
/** The Repository place (GITHUB.md): branches, history, pull requests, issues, stashes, conflicts. */
export const GitPlace = new Lazy(withCss([workCss, threadCss, reviewCss, gitCss], () => import('../screens/git/GitPlace.svelte')));
/** The review's files in the list's place while she reviews (round 9), loaded with the review. */
export const ReviewFiles = new Lazy(withCss(reviewCss, () => import('../screens/ReviewFiles.svelte')));
/** New thread on a computer, in the thread pane (round 25), loaded when first opened or once the page is idle. */
export const NewPane = new Lazy(withCss([workCss, composeCss], () => import('../screens/compose/NewThreadPane.svelte')));
/** New thread as a page on a phone and the Fold's right page (round 25), loaded when first opened. */
export const NewPage = new Lazy(withCss(composeCss, () => import('../phone/NewPage.svelte')));
/** A thread's conversation on a phone or a Fold (with the composer and round 2), loaded when one is first opened. */
export const PhoneThread = new Lazy(() => import('../phone/PThread.svelte'));
/** What a phone's sheets need only once one of them asks: the composer of New thread, the git dialogs, sign-in. */
export const SheetComposer = new Lazy(withCss(composeCss, () => import('../screens/Composer.svelte')));
export const SheetGit = new Lazy(() => import('../screens/GitAsk.svelte'));
export const SheetSignIn = new Lazy(() => import('../screens/SignIn.svelte'));
/** Round 2 in a thread's top bar: where it works, its pull request, and its More menu's new items. */
export const HeadWork = new Lazy(withCss(workCss, () => import('../screens/HeadWork.svelte')));
/** Round 11: a thread's More menu on a computer, grouped (screens/bar/MoreItems.svelte). */
export const MoreItems = new Lazy(withCss(workCss, () => import('../screens/bar/MoreItems.svelte')));
export const Phone = new Lazy(withCss([phoneCss, plistsCss, workCss, threadCss, composeCss, firstrunCss, farNoteCss, offlineCss, phone14Css, phoneSolarCss], () => import('../phone/PhoneApp.svelte')));
export const Fold = new Lazy(withCss([phoneCss, plistsCss, workCss, threadCss, composeCss, firstrunCss, farNoteCss, offlineCss, phone14Css, phoneSolarCss], () => import('../phone/FoldApp.svelte')));
export const Reach = new Lazy(withCss([phoneCss, firstrunCss], () => import('../phone/Reach.svelte')));
export const Connect = new Lazy(withCss([phoneCss, firstrunCss], () => import('../phone/Connect.svelte')));
export const FirstSteps = new Lazy(withCss(firstCss, () => import('../screens/first/FirstSteps.svelte')));
export const FirstAgents = new Lazy(withCss(firstCss, () => import('../screens/first/FirstAgents.svelte')));
/** Inbox zero's day (POLISH.md 20, 57): shown only when nothing is left, so not in the first script. */
export const ZeroDay = new Lazy(() => import('../screens/ZeroDay.svelte'));
/** The Threads list's state chips (POLISH.md 39) and a row's quick actions (40): loaded with the Threads list and on
 *  the first pointer over a list or keyboard focus on a row. */
export const Chips = new Lazy(() => import('../screens/StateChips.svelte'));
export const RowActs = new Lazy(() => import('../screens/RowActions.svelte'));
/** Lumen's own right-click menu (POLISH.md 64): loaded when it first opens (context/open.svelte.ts). */
export const CtxMenu = new Lazy(withCss(ctxCss, () => import('../context/ContextHost.svelte')));
/** PROJECTS.md: a project's sheets (projects/open.svelte.ts), loaded the first time one opens. */
export const ProjectsSheets = new Lazy(withCss(projectsCss, () => import('../projects/ProjectsSheets.svelte')));
// Round 14 (lane r14-phone, Sam's 19): a phone's and a Fold's Settings is an index of its parts (phone/PSettings.svelte).
export const SettingsPage = new Lazy(withCss([settingsCss, cardsCss], () => import('../phone/PSettings.svelte')));
/** Settings on a computer: its own pop-up over the app (POLISH.md), loaded when first opened. */
export const SettingsDialog = new Lazy(withCss([settingsCss, cardsCss], () => import('../screens/settings/SettingsDialog.svelte')));

/** Warm the conversation and frequent controls. Review, More and visual renderers load on demand. */
export function preloadWhenIdle(layout: 'computer' | 'fold' | 'phone' = 'computer') {
  const go = () => {
    if (document.hidden) return document.addEventListener('visibilitychange', go, { once: true });
    void import('./motion.svelte').then((m) => m.loadMotion());
    if (layout === 'computer') {
      void ThreadPane.get();
      void CommandMenu.get();
      void NewPane.get();
      void HeadWork.get();
      return;
    }
    void ThreadPane.get();
    void PhoneThread.get();
    // Thread code stays hot. Utility pages can wait until the first interaction has settled.
    if (layout === 'phone') setTimeout(() => {
      if (!document.hidden) void Phone.get().then(() => import('../phone/lazy-phone.svelte').then((m) => m.preloadPhone()));
    }, 3000);
    if (layout === 'fold') void Fold.get();
  };
  if ('requestIdleCallback' in window) requestIdleCallback(go, { timeout: 2000 });
  else setTimeout(go, 300);
}
/** The polish kit's gallery (?kit=1, Next/docs/reports/R4-KIT.md): every shared piece at its sizes, for the checkers,
 *  the pictures and the lanes that use them. Never in the first script. */
export const UsagePop = new Lazy(withCss(usageViewCss, () => import('../screens/UsagePop.svelte')));
export const UsageView = new Lazy(withCss(usageViewCss, () => import('../screens/UsageView.svelte')));
export const Kit = new Lazy(withCss(kitCss, () => import('../screens/KitGallery.svelte')));
/** Bots (BOTS.md). */
export const BotsPage = new Lazy(withCss([workCss, threadCss, settingsCss, botsCss, bots13Css, bots14Css], () => import('../bots/BotsPage.svelte')));
/** Schedules (SCHEDULES.md): a computer's place, and a phone's or a Fold's page; loaded when first opened. */
export const SchedulesPlace = new Lazy(withCss([workCss, schedCss, composeCss], () => import('../schedules/Schedules.svelte')));
export const SchedulesPage = new Lazy(withCss([workCss, schedCss], () => import('../schedules/PSchedules.svelte')));
/** Spending (SHELL-02): a computer's place, a phone's or a Fold's page, and a thread's usage; loaded when first opened. */
export const SpendPlace = new Lazy(withCss([spendCss, usageViewCss, spend13Css], () => import('../screens/spend/SpendPlace.svelte')));
export const SpendPage = new Lazy(withCss([spendCss, usageViewCss, spend13Css], () => import('../screens/spend/PSpend.svelte')));
export const ThreadUsage = new Lazy(withCss(spendCss, () => import('../screens/spend/ThreadUsage.svelte')));
/** Settings' Spending and limits, and the line over the message box: each loaded when first shown. */
export const SendCostPart = new Lazy(withCss(spendLineCss, () => import('../screens/spend/SendCost.svelte')));
