import { replyText } from '../screens/steps/reply-text';
// This device's voice (round 9, lane voice): what it can do (read once, when something first needs it), her
// choices (kept on this device only: which voice, how fast, read replies aloud, each bot's voice), who is listening
// now (the light), and reading a reply aloud. Nothing here runs while nothing is heard or said.
import { lang, speakable, speech, type Caps, type Speech } from './speech';

import { localAvailable, localListen, manage, models, type Action, type Item, type Model } from './local';
import { cleanup } from './cleanup';
import { canHold, shortcut, shortcuts } from './hold';

export type Pace = 'slow' | 'usual' | 'fast';
export interface Prefs {
  /** Read each reply in the thread on screen as it finishes. */
  read: boolean;
  /** The voice for replies (an id from `caps.speak.voices`); none: the system's own. */
  voice?: string;
  pace: Pace;
  model?: Model;
  language?: string;
  fillers?: boolean;
  grammar?: boolean;
  shortcut?: string;
  /** Each bot's voice on this device. */
  bots: Record<string, string>;
}
const KEY = 'lumen.voice';
const RATE: Record<Pace, number> = { slow: 0.85, usual: 1, fast: 1.2 };

function readPrefs(): Prefs {
  const none: Prefs = { read: false, pace: 'usual', bots: {} };
  try {
    const p = JSON.parse(localStorage.getItem(KEY) ?? 'null') as Partial<Prefs> | null;
    if (!p || typeof p !== 'object') return none;
    return {
      read: p.read === true,
      language: typeof p.language === 'string' && /^[a-z]{2,3}(-[a-z0-9]{2,8})*$/i.test(p.language) ? p.language : undefined,
      model: p.model === 'tiny' || p.model === 'base' || p.model === 'small' ? p.model : undefined,
      fillers: p.fillers === true,
      grammar: p.grammar === true,
      shortcut: p.shortcut && shortcuts.includes(p.shortcut) ? p.shortcut : '',
      ...(typeof p.voice === 'string' ? { voice: p.voice } : {}),
      pace: p.pace === 'slow' || p.pace === 'fast' ? p.pace : 'usual',
      bots: p.bots && typeof p.bots === 'object' ? Object.fromEntries(Object.entries(p.bots).filter(([, v]) => typeof v === 'string')) : {},
    };
  } catch {
    return none;
  }
}

class Voice {
  caps = $state.raw<Caps | null>(null);
  prefs = $state<Prefs>(readPrefs());
  /** What listens now: the light shows while it is set. */
  ears = $state<'dictate' | 'call' | null>(null);
  /** The reply being read aloud (its entry id), or null. */
  reading = $state<string | null>(null);
  /** The download of on-device speech, while it runs. */
  installing = $state(false);
  items = $state.raw<Item[]>([]);
  changing = $state<Model | null>(null);
  progress = $state(0);
  problem = $state('');
  shortcutError = $state(false);
  modelError = $state(false);
  private initialized = false;
  private s: Speech | null = null;

  async setShortcut(key: string) {
    try {
      await shortcut(key);
      this.set({ shortcut: key });
      this.shortcutError = false;
    } catch {
      this.shortcutError = true;
    }
  }

  async change(id: Model, action: Action) {
    if (this.changing || this.ears) return;
    this.changing = id;
    this.problem = '';
    this.progress = 0;
    try {
      await manage(id, action, (n) => { this.progress = n; });
      this.modelError = false;
      if (action !== 'delete') this.set({ model: id });
      else if (this.prefs.model === id) this.set({ model: undefined });
      await this.again();
    } catch (e) {
      if (e === 'cancelled') return;
      this.problem = e === 'integrity' ? `Verification failed. Choose the original ggml-${id}.bin file or download it again.`
        : e === 'read' && action === 'import' ? 'Could not read this file. Choose a local copy.'
        : e === 'storage' ? 'Check available space and file permissions.'
        : e === 'busy' ? 'A model is being changed in another window.'
        : 'Could not complete the model change. Check your connection and try again.';
    } finally {
      this.changing = null;
    }
  }

  get language() { return this.prefs.language || lang(); }

  clean(text: string) {
    const paragraph = text.startsWith('\n\n');
    const clean = cleanup(text.trim(), this.language, this.prefs.fillers, this.prefs.grammar);
    return paragraph && clean ? '\n\n' + clean : clean;
  }
  private loading: Promise<Caps> | null = null;
  private revision = 0;
  private playback = 0;
  private saying: { stop(): void } | null = null;

  /** What this device can do, read once. */
  load(): Promise<Caps> {
    const revision = this.revision;
    this.loading ??= speech().then(async (s) => {
      const id = this.prefs.model;
      const c = await s.caps(!!id, this.language).catch((): Caps => ({ os: 'browser', listen: { ok: false, why: 'none' }, speak: { ok: false, why: 'no-voices' } }));
      const items = localAvailable() ? await models().catch(() => []) : [];
      // A storage event or model change may have superseded this probe.
      if (revision !== this.revision) return this.load();
      this.items = items;
      this.s = s;
      if (id) {
        const ready = this.items.some((m) => m.id === id && m.installed);
        c.listen = ready ? { ok: true } : { ok: false, why: 'not-built' };
        this.s = { ...s, listen: (ears, language) => {
          this.modelError = false;
          return localListen(id, ears, language, () => {
            this.problem = 'The selected model could not be verified or loaded. Update it or choose a smaller model.';
            this.modelError = true;
          });
        } };
      }
      if (!this.initialized) {
        this.initialized = true;
        if (canHold(c.os) && this.prefs.shortcut) void this.setShortcut(this.prefs.shortcut);
        window.addEventListener('storage', (event) => {
          if (event.key !== KEY) return;
          const old = this.prefs;
          this.prefs = readPrefs();
          if (old.model !== this.prefs.model || old.language !== this.prefs.language) void this.again();
        });
      }
      this.caps = c;
      // The voices may come after the first read: read again when they do (an event, never a timer).
      if (!c.speak.ok) s.changed?.(() => void this.again());
      return c;
    });
    return this.loading;
  }
  async engine(): Promise<Speech> {
    await this.load();
    return this.s!;
  }
  /** Read again: after a download, or a refusal she may have changed in the system's settings. */
  async again() {
    this.revision++;
    this.loading = null;
    return this.load();
  }
  /** Her key: downloads the system's on-device speech for her language. */
  async install(): Promise<boolean> {
    const s = await this.engine();
    if (!s.install) return false;
    this.installing = true;
    try {
      const ok = await s.install(this.language);
      await this.again();
      return ok;
    } finally {
      this.installing = false;
    }
  }
  set(p: Partial<Prefs>) {
    this.prefs = { ...this.prefs, ...p };
    try {
      localStorage.setItem(KEY, JSON.stringify(this.prefs));
    } catch {
      /* no storage: kept for this session */
    }
  }
  setBotVoice(botId: string, voice: string | null) {
    const bots = { ...this.prefs.bots };
    if (voice) bots[botId] = voice;
    else delete bots[botId];
    this.set({ bots });
  }
  get rate() {
    return RATE[this.prefs.pace];
  }
  /** A voice that is still on this device, or none (the system's own). */
  voiceFor(botId?: string): string | undefined {
    const c = this.caps;
    const have = c?.speak.ok ? c.speak.voices : [];
    const want = (botId && this.prefs.bots[botId]) || this.prefs.voice;
    return want && have.some((v) => v.id === want) ? want : undefined;
  }

  /** Says words aloud (replacing whatever is being said). */
  async say(text: string, o: { botId?: string; word?(at: number): void; end?(done: boolean): void; voice?: string } = {}) {
    const playback = ++this.playback;
    const s = await this.engine();
    if (this.playback !== playback) return void o.end?.(false);
    if (!this.caps?.speak.ok) return void o.end?.(false);
    this.saying?.stop();
    let mine: { stop(): void } | null = null;
    let over = false;
    mine = s.say(text, { voice: o.voice ?? this.voiceFor(o.botId), rate: this.rate }, {
      word: o.word,
      end: (done) => {
        over = true;
        if (mine && this.saying === mine) this.saying = null;
        o.end?.(done);
      },
    });
    if (!over) this.saying = mine;
    return mine;
  }
  hush() {
    this.playback++;
    const s = this.saying;
    this.saying = null;
    s?.stop();
    this.reading = null;
  }
  /** Reads a reply aloud, or stops it when it is the one being read. */
  async read(entryId: string, markdown: string, botId?: string) {
    if (this.reading === entryId) return this.hush();
    const t = speakable(replyText(markdown));
    if (!t) return;
    this.reading = entryId;
    await this.say(t, {
      botId,
      end: () => {
        if (this.reading === entryId) this.reading = null;
      },
    });
  }
}

export const voice = new Voice();
