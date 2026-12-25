// Lumi and bots (docs/BOTS.md): the bots, the one open in the Bots page, its chat (a ThreadView of its conversation,
// which the engine never lists) and its activity. Made the first time Bots opens or a thread's "@" asks for the bots;
// not in the first script.
import { SvelteMap } from 'svelte/reactivity';
import * as P from '../protocol/types';
import type { App } from '../state/app.svelte';
import { ThreadView } from '../state/thread.svelte';
import { WBT } from './words-bots';
import { answerFailed } from './words-botask';
import type { AnswerVia } from '../screens/cards/qstate.svelte';

import type { Section } from './overview';

export type BotTab = 'memory' | 'chat' | 'activity' | 'settings';

const DRAFT = 'lumen.botDraft.';

export class Bots {
  list = $state.raw<P.Bot[]>([]);
  paused = $state(false);
  loaded = $state(false);
  /** The bot open in the page; on a phone none shows the list. */
  section = $state<Section>('Today');
  overview(section: Section) {
    this.endSearch();
    this.open(null);
    this.section = section;
  }
  sel = $state<string | null>(null);
  tab = $state<BotTab>('chat');
  /** The New bot form is open. */
  making = $state(false);
  /** Round 13: the Settings section to bring into view when Settings opens (the head's agent key: `runs`). */
  focus = $state<string | null>(null);
  refresh = $state(0);
  readonly sending = new SvelteMap<string,boolean>();
  readonly uncertain = new SvelteMap<string,{text:string;attachments:string[];thread:string}>();
  readonly activity = new SvelteMap<string, P.BotActivity[]>();
  readonly more = new SvelteMap<string, boolean>();
  /** The open bot's conversation, or an earlier one of it. */
  chat = $state.raw<ThreadView | null>(null);
  /** Round 9: what is searched for (in the list: every bot; in a conversation: that bot), what was found, and the
   *  message a found row opened, for the conversation to scroll to and point out. */
  query = $state('');
  scope = $state<string | null>(null);
  hits = $state.raw<P.BotSearchHit[] | null>(null);
  jump = $state<{ threadId: string; entryId: string; at: number } | null>(null);
  /** R20-LUMIASK: the question last answered in a bot's chat, so its card shows what was answered until the bot asks
   *  again or the chat changes. */
  answered = $state.raw<{ threadId: string; pd: P.QuestionPending; words: string; skipped: boolean } | null>(null);
  private seq = 0;
  private offs: (() => void)[] = [];
  private loading: Promise<void> | null = null;

  constructor(readonly app: App) {
    this.offs.push(app.engine.listen((f) => this.onEvent(f)));
    // After a reconnect the engine sends nothing of a thread no longer open: read again.
    this.offs.push(
      app.engine.onStatus((s) => {
        if (s !== 'open' || !this.loaded) return;
        this.loading = null;
        void this.load(true).then(() => {
          this.refresh++;
          const c = this.chat;
          if (c) void this.openChat(c.id, true);
        });
      }),
    );
  }

  get bot(): P.Bot | undefined {
    return this.list.find((b) => b.id === this.sel);
  }
  find(id: string | undefined) {
    return id ? this.list.find((b) => b.id === id) : undefined;
  }
  get unread() {
    return this.list.some((b) => b.unread);
  }

  /** The bots. `peek`: only read them (a thread's "@"); opening Bots the first time makes Lumi. */
  load(peek = false): Promise<void> {
    if (this.loaded && peek) return Promise.resolve();
    this.loading ??= (async () => {
      try {
        const s = await this.app.engine.call('bots.get', peek ? { peek: true } : {});
        this.take(s);
      } catch (e) {
        this.app.fail(e);
      } finally {
        if (peek) this.loading = null;
      }
    })();
    return this.loading;
  }
  private take(s: P.BotsState) {
    this.list = [...s.bots].sort((a, b) => a.order - b.order);
    this.paused = s.paused;
    this.loaded = true;
    if (this.sel && !this.list.some((b) => b.id === this.sel)) this.sel = null;
  }

  private onEvent(f: P.EventFrame) {
    switch (f.event) {
      case 'bot': {
        const b = f.data.bot;
        const i = this.list.findIndex((x) => x.id === b.id);
        const next = [...this.list];
        if (i < 0) next.push(b);
        else next[i] = b;
        this.list = next.sort((a, x) => a.order - x.order);
        return;
      }
      case 'bot.gone':
        this.list = this.list.filter((b) => b.id !== f.data.id);
        this.activity.delete(f.data.id);
        this.more.delete(f.data.id);
        this.uncertain.delete(f.data.id);
        if (this.sel === f.data.id) this.select(null);
        return;
      case 'bots':
        this.take(f.data.bots);
        return;
      case 'bot.activity': {
        const a = f.data.activity;
        const have = this.activity.get(a.botId);
        if (have && !have.some(row => row.id === a.id)) this.activity.set(a.botId, [a, ...have].slice(0, 500));
        return;
      }
    }
    const c = this.chat;
    if (c && P.THREAD_EVENTS.has(f.event) && (f.data as { threadId?: string }).threadId === c.id) c.onEvent(f);
  }

  /** Round 9: words in the bots' conversations and memory (one bot's with `scope`), 250 ms after the last key. */
  private searchT: ReturnType<typeof setTimeout> | undefined;
  search(q: string, scope: string | null = this.scope) {
    this.query = q;
    this.scope = scope;
    clearTimeout(this.searchT);
    const words = q.trim();
    if (!words) {
      this.hits = null;
      return;
    }
    const n = ++this.seq;
    this.searchT = setTimeout(async () => {
      try {
        const r = await this.app.engine.call('bot.search', { ...(scope ? { id: scope } : {}), query: words, limit: 40 });
        if (n === this.seq) this.hits = r.hits;
      } catch (e) {
        if (n === this.seq) this.hits = [];
        this.app.fail(e);
      }
    }, 250);
  }
  endSearch() {
    clearTimeout(this.searchT);
    this.seq++;
    this.query = '';
    this.scope = null;
    this.hits = null;
  }
  /** A found message: its bot's conversation (now or earlier) opens at it. */
  openHit(h: P.BotSearchHit) {
    if (!h.threadId || !h.entryId) return;
    this.jump = { threadId: h.threadId, entryId: h.entryId, at: Date.now() };
    this.endSearch();
    this.making = false;
    this.select(h.botId);
    this.tab = 'chat';
    void this.openChat(h.threadId);
  }
  /** Round 9: the person's answer to a job's request for a secret; none: declined. */
  async secret(id: string, askId: string, value?: string): Promise<boolean> {
    try {
      await this.app.engine.call('bot.secret', { id, askId, ...(value ? { value } : {}) });
      return true;
    } catch (e) {
      this.app.fail(e);
      return false;
    }
  }
  /** The bots' unseen lines, for the tab's count. */
  get unseen() {
    return this.list.reduce((a, b) => a + (b.unread ? (b.unreadCount ?? 1) : 0), 0);
  }

  /** Opens a bot on a tab: its conversation now, or (`threadId`) an earlier one. */
  open(id: string | null, tab: BotTab = this.tab) {
    this.making = false;
    this.select(id);
    this.tab = tab;
    const b = this.bot;
    if (b && tab === 'chat') void this.openChat(b.threadId);
    if (b && tab === 'activity') void this.loadActivity(b.id);
  }
  private select(id: string | null) {
    if (id === this.sel) return;
    this.sel = id;
    if (!id) this.closeChat();
  }
  async openChat(threadId: string, again = false) {
    if (!again && this.chat?.id === threadId && this.chat.loaded) return;
    this.closeChat();
    const v = new ThreadView(this.app, threadId);
    this.chat = v;
    try {
      const d = await this.app.engine.threadOpen({ id: threadId });
      if (this.chat === v) v.load(d);
    } catch (e) {
      if (this.chat === v) v.error = true;
      this.app.fail(e);
    }
  }
  closeChat() {
    const c = this.chat;
    if (!c) return;
    c.closed = true;
    this.chat = null;
    void this.app.engine.threadClose({ id: c.id }).catch(() => {});
  }

  async loadActivity(id: string, older = false) {
    const have = this.activity.get(id) ?? [];
    if (older && !this.more.get(id)) return;
    try {
      const r = await this.app.engine.call('bot.activity', { id, limit: 100, ...(older && have.length ? { before: have[have.length - 1].at } : {}) });
      if (!this.find(id)) return;
      const live = this.activity.get(id) ?? [];
      const page = older ? [...live, ...r.activity] : [...live.filter(a => !have.includes(a)), ...r.activity];
      this.activity.set(id, [...new Map(page.map(row => [row.id,row])).values()]);
      this.more.set(id, r.more);
    } catch (e) {
      this.app.fail(e);
    }
  }

  async put(p: P.BotPut): Promise<P.Bot | null> {
    try {
      const { bot } = await this.app.engine.call('bots.put', p);
      const i = this.list.findIndex((x) => x.id === bot.id);
      if (i < 0) this.list = [...this.list, bot].sort((a, x) => a.order - x.order);
      return bot;
    } catch (e) {
      this.app.fail(e);
      return null;
    }
  }
  async remove(id: string) {
    try {
      await this.app.engine.call('bots.remove', { id });
      this.list = this.list.filter((b) => b.id !== id);
      if (this.sel === id) this.select(null);
      this.app.say(WBT.removed);
    } catch (e) {
      this.app.fail(e);
    }
  }
  async pause(paused: boolean) {
    try {
      this.take(await this.app.engine.call('bots.pause', { paused }));
    } catch (e) {
      this.app.fail(e);
    }
  }
  async fresh(id: string) {
    try {
      const { bot } = await this.app.engine.call('bot.fresh', { id });
      this.list = this.list.map((b) => (b.id === bot.id ? bot : b));
      await this.openChat(bot.threadId);
    } catch (e) {
      this.app.fail(e);
    }
  }

  /** The person writes to a bot. False when it did not start (the words say why). */
  async send(id: string, text: string, attachments: string[] = []): Promise<boolean> {
    if(this.sending.has(id)) return false;
    const previous=this.uncertain.get(id);
    if(previous && previous.thread===this.find(id)?.threadId && previous.text===text) {
      this.app.warn('Check the previous delivery in bot chat before sending it again.');
      return false;
    }
    const thread=this.find(id)?.threadId;
    const view=thread && this.chat?.id===thread ? this.chat : null;
    const before=view?.loaded ? new Set(view.entries.map(e=>e.id)) : null;
    this.sending.set(id,true);
    try {
      const r = await this.app.engine.call('bot.send', { id, text, ...(attachments.length ? { attachments } : {}) });
      if (!r.started) this.app.say(WBT.refused(r.refused, this.find(id)?.name ?? ''));
      return r.started;
    } catch (e) {
      if(thread && (!(e instanceof P.EngineError) || ['internal','unavailable'].includes(e.code))) {
        // A response can be lost after the message arrives. Refresh once,
        // without starting another job or relying on the device clock.
        if(view && before && this.chat===view && this.app.status==='open') {
          await this.openChat(thread,true);
          if(this.chat?.id===thread && this.chat.entries.some(row=>row.type==='user' && !row.via &&
            !before.has(row.id) && row.text===text && (row.attachments??[]).map(a=>a.id).join()===attachments.join())) {
            this.app.say('Found the message in chat. Check there for the result.');
            return true;
          }
        }
        this.uncertain.set(id,{text,attachments,thread});
        this.app.warn('Delivery unconfirmed. Check the chat before sending again.');
      } else this.app.fail(e);
      return false;
    } finally {
      this.sending.delete(id);
    }
  }
  async mention(botId: string, threadId: string, text: string, aside?: string): Promise<boolean> {
    try {
      const r = await this.app.engine.call('bot.mention', { botId, threadId, text, ...(aside ? { aside } : {}) });
      const name = this.find(botId)?.name ?? '';
      if (!aside || !r.started) this.app.say(r.started ? WBT.mentioned(name) : WBT.refused(r.refused, name));
      return r.started;
    } catch (e) {
      this.app.fail(e);
      return false;
    }
  }
  async stop(id: string) {
    const b = this.find(id);
    if (b) await this.app.engine.threadStop({ id: b.threadId }).catch((e) => this.app.fail(e));
  }
  /** A request in a bot's chat, allowed or denied. R20-LUMIASK: a failure says why in words. */
  async answer(p: P.Params<'pending.answer'>, bot?: P.Bot) {
    await this.app.engine.pendingAnswer(p).catch((e) => (bot ? this.app.warn(answerFailed(e, bot.name)) : this.app.fail(e)));
  }
  /** R20-LUMIASK: a question in a bot's chat. Redfox's card asked two questions and its key sent one choice, which the
   *  engine refuses ("That did not go through.", four times): every question of the card goes at once, as a thread's
   *  card sends them, and a failure says why. The bot's conversation is on this computer (a bot lives where it was
   *  made, SET.md), so the answer goes to this engine by the pending's id. True once the bot has it. */
  async answerQuestion(bot: P.Bot, pd: P.QuestionPending, p: { answers: P.QuestionAnswer[] } | { skip: true }, words: string): Promise<boolean> {
    try {
      await this.app.engine.pendingAnswer({ id: pd.id, ...p });
    } catch (e) {
      this.app.warn(answerFailed(e, bot.name, 1 + (pd.more?.length ?? 0)));
      return false;
    }
    this.answered = { threadId: bot.threadId, pd, words, skipped: 'skip' in p };
    return true;
  }
  /** Where a bot's question card sends its answers (QuestionCard's `via`). */
  via(bot: P.Bot): AnswerVia {
    return { name: bot.name, answer: (pd, p, words) => this.answerQuestion(bot, pd, p, words) };
  }

  // A draft is kept on this device only (BOTS.md); the browser's storage may be closed, so every touch may fail.
  draft(id: string): string {
    try {
      return localStorage.getItem(DRAFT + id) ?? '';
    } catch {
      return '';
    }
  }
  saveDraft(id: string, text: string) {
    try {
      if (text) localStorage.setItem(DRAFT + id, text);
      else localStorage.removeItem(DRAFT + id);
    } catch {
      /* no storage */
    }
  }

  dispose() {
    clearTimeout(this.searchT);
    this.closeChat();
    for (const o of this.offs) o();
  }
}

const stores = new WeakMap<App, Bots>();
/** r23-dictionary: the bots as far as they were read, without making the store. */
export function botsRead(app: App): readonly P.Bot[] {
  return stores.get(app)?.list ?? [];
}
/** The app's bots, made once. */
export function bots(app: App): Bots {
  let b = stores.get(app);
  if (!b) {
    b = new Bots(app);
    stores.set(app, b);
  }
  return b;
}
