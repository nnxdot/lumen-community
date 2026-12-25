// A call with a bot (round 9, lane voice; BOTS-23, PLATFORM-21; bots-call.png): she talks, the device hears her,
// the call knows she has finished (turns.ts) and sends what she said to the bot (`bot.say`); the answer is read aloud
// a sentence at a time as it is written, and talking over it stops it. What was said stays in the bot's
// conversation as its own messages; hanging up writes one call line (`bot.call`). Mute, Speaker and Type as drawn;
// a request comes up as a card and is answered with a tap. One call at a time, on this device; a timer ticks only
// while a call is on.
import { dictation } from './dictionary/dictation';
import type { App } from '../state/app.svelte';
import { ThreadView } from '../state/thread.svelte';
import * as P from '../protocol/types';
import { bots } from '../bots/bots.svelte';
import { sentences, speakable, type Hearing } from './speech';
import { interrupts, isEcho, joined, pauseFor } from './turns';
import { voice } from './voice.svelte';
import { WV } from './words-voice';
import { WBT } from '../bots/words-bots';
import { CallTurn } from './calls';
import { live } from './slots.svelte';

export type Phase = 'starting' | 'listening' | 'thinking' | 'speaking';

class Call {
  bot = $state<string | null>(null);
  since = $state(0);
  now = $state(0);
  small = $state(false);
  muted = $state(false);
  speaker = $state(true);
  typing = $state(false);
  phase = $state<Phase>('starting');
  /** What she is saying now: the settled stretches and the one being heard. */
  settled = $state<string[]>([]);
  live = $state('');
  /** Her last turn, shown under You while the bot thinks and speaks. */
  mine = $state('');
  /** The answer being read, as it is said aloud, and how much of it has been said. */
  reply = $state<{ id: string; text: string } | null>(null);
  said = $state(0);
  level = $state(0);
  error = $state<string | null>(null);
  view = $state.raw<ThreadView | null>(null);
  screen = $state.raw<HTMLVideoElement | null>(null);
  private shareRequest = 0;
  stopSharing() {
    this.shareRequest++;
    const video = this.screen;
    this.screen = null;
    if (video) {
      (video.srcObject as MediaStream | null)?.getTracks().forEach(t=>t.stop());
      video.srcObject = null;
    }
  }
  async share() {
    this.stopSharing();
    const token = this.shareRequest;
    let stream: MediaStream | undefined;
    try {
      stream = await navigator.mediaDevices.getDisplayMedia({video:true,audio:false});
      if (!this.bot || this.small || token!==this.shareRequest) return;
      const video = document.createElement('video');
      video.muted=true;
      video.playsInline=true;
      video.srcObject=stream;
      const track=stream.getVideoTracks()[0];
      track.onended=()=>{if(token===this.shareRequest)this.stopSharing()};
      await video.play();
      if (token===this.shareRequest && this.bot && !this.small && track.readyState==='live') this.screen=video;
    } catch(e) {
      if (token===this.shareRequest && (e as Error).name!=='NotAllowedError') this.error='Could not start screen sharing.';
    } finally {
      if (this.screen?.srcObject!==stream) stream?.getTracks().forEach(t=>t.stop());
    }
  }
  private app: App | null = null;
  private hearing: Hearing | null = null;
  private turnT: ReturnType<typeof setTimeout> | undefined;
  private tickT: ReturnType<typeof setInterval> | undefined;
  private offs: (() => void)[] = [];
  private turn: CallTurn | null = null;
  private generation = 0;
  private playback = 0;
  private emptyT?: ReturnType<typeof setTimeout>;
  private syncT?: ReturnType<typeof setTimeout>;
  /** The sentences of the answer already given to the voice, and the one being said. */
  private queued = 0;
  private sayingNow = false;
  private restarts: number[] = [];
  private decoding = 0;

  get on() {
    return !!this.bot;
  }
  get heard() {
    return joined(this.settled, this.live);
  }
  get seconds() {
    return Math.max(0, Math.floor((this.now - this.since) / 1000));
  }
  botOf(app: App) {
    return this.bot ? bots(app).find(this.bot) : undefined;
  }

  /** Starts a call with the bot; true when it began. Asks for the microphone with the system's prompt the first time. */
  async start(app: App, botId: string): Promise<boolean> {
    if (this.bot === botId) return void (this.small = false), true;
    if (this.bot) await this.end();
    const c = await voice.load();
    if (!c.listen.ok || voice.ears || voice.changing) return false;
    const b = bots(app).find(botId);
    if (app.guest || !b?.on || bots(app).paused) return false;
    voice.hush();
    voice.ears = 'call';
    this.app = app;
    this.bot = botId;
    this.restarts = [];
    this.since = Date.now();
    this.now = this.since;
    Object.assign(this, { small: false, muted: false, speaker: c.speak.ok, typing: false, phase: 'starting', settled: [], live: '', mine: '', reply: null, said: 0, level: 0, error: null });
    this.tickT = setInterval(() => (this.now = Date.now()), 1000);
    live.call = true;
    await this.watch(b.threadId);
    this.hear();
    return true;
  }

  /** The bot's conversation, kept open while the call is on even when its page closes it. */
  private async watch(threadId: string) {
    const app = this.app!;
    const v = new ThreadView(app, threadId);
    this.view = v;
    this.offs.push(
      app.engine.listen((f) => {
        if (this.view === v && P.THREAD_EVENTS.has(f.event) && (f.data as { threadId?: string }).threadId === threadId) {
          v.onEvent(f);
          this.follow();
        }
      }),
    );
    const open = async () => {
      try {
        const d = await app.engine.threadOpen({ id: threadId });
        if (this.view === v) {
          v.load(d);
          this.follow();
        }
      } catch (e) {
        app.fail(e);
      }
    };
    // The page's own conversation closing it on the engine (bots.svelte.ts's closeChat) must not end the call's.
    const b = bots(app);
    const close = b.closeChat.bind(b);
    b.closeChat = () => {
      const was = b.chat?.id;
      close();
      if (was === threadId && this.view === v) void open();
    };
    this.offs.push(() => (b.closeChat = close));
    await open();
  }

  private hear() {
    if (!this.bot || this.muted || this.hearing) return;
    const me = { stopped: false };
    // Decoding may outlast playback. Keep the reference for each in-flight
    // phrase so a late echo cannot become a new turn once playback ends.
    const playback: string[] = [];
    let h: Hearing | null = null;
    void voice.engine().then((s) => {
      if (me.stopped || !this.bot) return;
      voice.ears = 'call';
      // r23-dictionary: the names she says to a bot, spelled as Lumen spells them.
      const d = dictation(this.app!, null);
      h = s.listen(
        {
          activity: () => {
            if (me.stopped) return;
            clearTimeout(this.turnT);
            playback.push(this.phase === 'speaking' && this.reply ? speakable(this.reply.text) : '');
            this.decoding++;
          },
          part: (t) => {
            if (me.stopped) return;
            const text = d.correct(voice.clean(t));
            // Show previews, but never send or interrupt on provisional words.
            if (this.decoding) this.live = text;
            else this.heardWords(() => (this.live = text));
          },
          final: (t) => {
            if (me.stopped) return;
            this.decoding = Math.max(0, this.decoding - 1);
            const over = playback.shift();
            this.heardWords(() => {
              const text = d.correct(voice.clean(t));
              if (text && !(over && isEcho(t, over))) this.settled = [...this.settled, text];
              this.live = '';
            });
          },
          level: (n) => (this.level = n),
          end: (why) => {
            if (this.hearing !== hearing) return;
            this.hearing = null;
            if (voice.ears === 'call') voice.ears = null;
            this.level = 0;
            if (!this.bot || me.stopped) return;
            if (why === 'denied' || why === 'no-mic' || (why && voice.prefs.model)) {
              this.deaf();
              this.error = why === 'failed' ? (voice.prefs.model && voice.modelError ? voice.problem : WV.failed) : WV.why(why, voice.caps?.os ?? 'browser');
              this.muted = true;
              return;
            }
            // A recogniser that stops by itself (a pause, a limit of its own) is started again; one that cannot
            // keep going is let go, with a word.
            const now = Date.now();
            this.restarts = [...this.restarts.filter((x) => now - x < 4000), now];
            if (this.restarts.length > 4) {
              this.error = WV.failed;
              this.muted = true;
              return;
            }
            this.hear();
          },
        },
        voice.language,
        d.hints,
      );
      if (this.phase === 'starting') this.phase = 'listening';
    });
    const hearing: Hearing = {
      stop: () => {
        me.stopped = true;
        h?.stop();
      },
      cancel: () => {
        me.stopped = true;
        h?.cancel();
        if (voice.ears === 'call') voice.ears = null;
      },
    };
    this.hearing = hearing;
  }
  private deaf() {
    clearTimeout(this.turnT);
    this.decoding = 0;
    this.live = '';
    this.settled = [];
    const h = this.hearing;
    this.hearing = null;
    h?.cancel();
    this.level = 0;
  }

  /** Words heard: while the bot speaks they stop it if they are hers; otherwise her turn waits for its pause. */
  private heardWords(put: () => void) {
    put();
    const words = this.heard;
    if (this.view?.pending.length) {
      // A spoken "yes" must never approve or interrupt a pending action.
      this.live = '';
      this.settled = [];
      return;
    }
    if (this.phase === 'speaking' || this.phase === 'thinking') {
      const over = this.reply ? speakable(this.reply.text) : '';
      if (!interrupts(words, over)) {
        // Its own voice coming back, or a cough: dropped.
        if (this.phase === 'speaking') ((this.settled = []), (this.live = ''));
        return;
      }
      void this.interrupt();
    }
    clearTimeout(this.turnT);
    // A final transcript with punctuation has already crossed the speech
    // recognizer's endpoint. Keep longer pauses for unfinished phrases.
    const wait = !this.live && /[.?!]$/.test(words) ? 450 : pauseFor(words);
    if (!this.decoding && Number.isFinite(wait)) this.turnT = setTimeout(() => void this.turnOver(), wait);
  }

  /** Invalidate late engine and playback callbacks before stopping audio. */
  private resetTurn() {
    this.generation++;
    this.turn = null;
    clearTimeout(this.syncT);
    clearTimeout(this.emptyT);
    this.emptyT = undefined;
    this.playback++;
    this.sayingNow = false;
    this.reply = null;
    voice.hush();
  }

  private async interrupt() {
    const own = this.turn?.answer(this.view?.entries ?? []);
    this.resetTurn();
    this.phase = 'listening';
    const b = this.app && this.bot ? bots(this.app).find(this.bot) : undefined;
    if (b && own?.state === 'working' && b.run === 'working') await bots(this.app!).stop(b.id);
  }

  /** Her turn is over: what she said goes to the bot. */
  private async turnOver() {
    const text = this.heard.trim();
    if (!text || !this.bot || this.muted || this.decoding) return;
    this.settled = [];
    this.live = '';
    await this.send(text, true);
  }

  /** Sends her words (said or typed) as what was said in the call. */
  async send(text: string, spoken = false) {
    const view = this.view;
    if (!view || !this.bot || !this.app || !text.trim()) return;
    if (view.pending.length) {
      this.error = WV.callWaiting;
      return;
    }
    this.resetTurn();
    const generation = this.generation;
    const current = () => this.generation === generation && this.view === view;
    this.error = null;
    const app = this.app;
    const id = this.bot;
    this.mine = text;
    this.said = 0;
    this.queued = 0;
    this.phase = 'thinking';

    // A job still writing from the turn before is stopped first (she talked over it).
    for (let i = 0; i < 30 && current() && this.busy(); i++) await new Promise((ok) => setTimeout(ok, 100));
    if (!current()) return;
    if (app.guest || !bots(app).find(id)?.on || bots(app).paused || (spoken && this.muted)) {
      this.phase = 'listening';
      return;
    }
    try {
      const turn = new CallTurn(view.entries, text);
      const shared = this.screen;
      const sharing = () => current() && shared===this.screen && !this.small && !(spoken && this.muted)
        && !view.pending.length && !app.guest && !!bots(app).find(id)?.on && !bots(app).paused;
      let image: string | undefined;
      if (shared) {
        const { frame,uploadFrame } = await import('./frame');
        if (sharing()) image = await uploadFrame(app,await frame(shared),sharing);
        if (!current()) return;
        if (!image || !sharing()) {
          this.phase='listening';
          this.error='Screen sharing stopped. The message was not sent.';
          return;
        }
      }
      const r = image ? await app.engine.call('bot.send',{id,text,attachments:[image]})
        : await app.engine.call('bot.say', { id, text });
      if (!current()) return;
      if (!r.started) {
        this.phase = 'listening';
        const name = this.botOf(app)?.name ?? '';
        this.error = r.refused === 'busy' ? WV.callBusy(name) : WBT.refused(r.refused, name);
        return;
      }
      // Entries can arrive before bot.say resolves. Only play accepted turns.
      this.turn = turn;
      this.follow();
      if (!this.reply) {
        this.syncT = setTimeout(async () => {
          if (!current() || this.reply) return;
          try {
            const d = await app.engine.threadOpen({ id: view.id });
            if (!current() || this.reply) return;
            view.load(d);
            this.follow();
          } catch (e) {
            if (current()) app.fail(e);
          }
          if (current() && !this.reply) {
            this.phase = 'listening';
            this.error = WV.callMissing;
          }
        }, 5000);
      }
    } catch (e) {
      if (!current()) return;
      this.error = WV.callMissing;
      this.phase = 'listening';
      app.fail(e);
    }
  }
  private busy() {
    const b = this.app && this.bot ? bots(this.app).find(this.bot) : undefined;
    return !!b && (b.run === 'working' || b.run === 'waiting');
  }

  /** The answer as it is written: each finished sentence is given to the voice; the rest once it ends. */
  follow() {
    const v = this.view;
    if (!v || !this.bot || !this.turn || this.phase === 'starting') return;
    if (this.phase === 'listening' && this.error !== WV.callEmpty && this.error !== WV.callMissing) return;
    const e = this.turn.answer(v.entries);
    if (!e) return;
    if (this.phase === 'listening') {
      if (this.heard || this.reply?.id === e.id) return;
      this.error = null;
      this.phase = 'thinking';
    }
    if (this.reply && this.reply.id !== e.id) {
      if (this.sayingNow) return;
      this.queued = this.said = 0;
    }
    const clean = e.text.replace(/^LUMEN-(?:JOB|(?:IMAGE|THREAD|SOURCE):.*)\s*$/gm, '').trim();
    const text = speakable(clean);
    this.reply = { id: e.id, text: clean };
    const ended = e.state !== 'working' && !e.goesOn;
    if (ended && !text) {
      // Wait for the follow-up entry before calling an empty quick job final.
      this.emptyT ??= setTimeout(() => {
        this.emptyT = undefined;
        if (this.reply?.id !== e.id) return;
        this.error = e.state === 'failed' ? WV.callFailed : e.state === 'stopped' ? WV.callStopped : WV.callEmpty;
        this.phase = 'listening';
      }, e.state === 'done' ? 1800 : 0);
      return;
    }
    clearTimeout(this.emptyT);
    this.emptyT = undefined;
    const { done, rest } = sentences(text);
    const all = ended && rest ? [...done, rest] : done;
    if (!this.speaker) {
      this.said = text.length;
      this.phase = ended ? 'listening' : 'thinking';
      return;
    }
    if (this.sayingNow || this.queued >= all.length) {
      if (!this.sayingNow) this.phase = ended ? 'listening' : 'thinking';
      return;
    }
    const s = all[this.queued];
    const from = all.slice(0, this.queued).join(' ').length + (this.queued ? 1 : 0);
    this.queued++;
    this.sayingNow = true;
    this.phase = 'speaking';
    const playback = ++this.playback;
    const finish = (done: boolean) => {
      if (this.playback !== playback || !this.bot) return;
      this.sayingNow = false;
      if (!done) {
        this.error = WV.callAudio;
        this.speaker = false;
      }
      this.said = from + s.length;
      this.follow();
    };
    void voice.say(s, {
      botId: this.bot,
      word: (at) => { if (this.playback === playback) this.said = from + at; },
      end: finish,
    }).catch(() => finish(false));
  }

  toggleMute() {
    this.muted = !this.muted;
    this.error = this.muted ? this.error : null;
    if (this.muted) this.deaf();
    else this.hear();
  }
  toggleSpeaker() {
    this.speaker = !this.speaker;
    if (!this.speaker) {
      this.playback++;
      voice.hush();
      this.sayingNow = false;
      this.follow();
    } else if (this.error === WV.callAudio && this.reply) {
      // Retry only the failed sentence, never the bot job.
      this.error = null;
      this.queued = Math.max(0, this.queued - 1);
      this.phase = 'thinking';
      this.follow();
    }
  }

  /** She hangs up: the voice and the hearing stop, and one call line is written in the bot's chat. */
  async end() {
    const app = this.app;
    const id = this.bot;
    const since = this.since;
    this.stopSharing();
    this.bot = null;
    live.call = false;
    clearTimeout(this.turnT);
    clearInterval(this.tickT);
    this.resetTurn();
    this.deaf();
    if (voice.ears === 'call') voice.ears = null;
    for (const o of this.offs.splice(0)) o();
    const v = this.view;
    this.view = null;
    this.app = null;
    if (!app || !id) return;
    if (v && bots(app).chat?.id !== v.id) void app.engine.threadClose({ id: v.id }).catch(() => {});
    try {
      await app.engine.call('bot.call', { id, since });
    } catch (e) {
      app.fail(e);
    }
  }
}

export const call = new Call();
