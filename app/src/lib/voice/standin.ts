// The checks' stand-in for a device's speech (?speech=standin): nothing is heard and nothing is spoken. A check says
// the words she would say (`window.__voice.hear`), and reads what Lumen would have said aloud (`spoken`). ?speech=none
// shows a device with no speech on it, ?speech=download one whose speech can be downloaded with her key.
import type { Caps, Ears, Hearing, Speech } from './speech';

export interface StandIn {
  /** Words she says: the whole of what is heard so far in this stretch; `final` settles it. */
  hear(text: string, final?: boolean): void;
  level(n: number): void;
  /** The system's prompt for the microphone: shown how many times, and whether it is answered no. */
  asked: number;
  refuse: boolean;
  listening: boolean;
  /** What was said aloud, in order; whether something is being said now; ends it as the system would. */
  spoken: { text: string; voice?: string; rate: number }[];
  speaking: boolean;
  finish(done?: boolean): void;
  /** Ends the hearing as the system would (a lost microphone). */
  lose(): void;
  installed: boolean;
  /** r23-dictionary: the words the last hearing was given to expect (the seam the checks read). */
  hints: string[];
}

export function standIn(mode: 'standin' | 'none' | 'download'): Speech {
  let ears: Ears | null = null;
  let granted = false;
  let saying: { end(done: boolean): void; word?(at: number): void } | null = null;
  const s: StandIn = {
    asked: 0,
    refuse: false,
    listening: false,
    spoken: [],
    speaking: false,
    installed: false,
    hints: [],
    hear(text, final = false) {
      if (!ears) return;
      if (final) ears.final(text);
      else ears.part(text);
    },
    level(n) {
      ears?.level?.(n);
    },
    finish(done = true) {
      const t = saying;
      saying = null;
      s.speaking = false;
      t?.end(done);
    },
    lose() {
      const e = ears;
      ears = null;
      s.listening = false;
      e?.end('failed');
    },
  };
  (window as unknown as { __voice: StandIn }).__voice = s;
  const voices = [
    { id: 'samantha', name: 'Samantha', lang: 'en-US' },
    { id: 'daniel', name: 'Daniel', lang: 'en-GB' },
    { id: 'karen', name: 'Karen', lang: 'en-AU' },
  ];
  return {
    async caps(): Promise<Caps> {
      if (mode === 'none') return { os: 'browser', listen: { ok: false, why: 'none' }, speak: { ok: false, why: 'no-voices' } };
      if (mode === 'download' && !s.installed) return { os: 'browser', listen: { ok: false, why: 'download' }, speak: { ok: true, voices } };
      return { os: 'browser', listen: { ok: true }, speak: { ok: true, voices } };
    },
    async install() {
      s.installed = true;
      return true;
    },
    listen(e, _lang, hints = []): Hearing {
      s.hints = [...hints];
      // The system's own prompt, the first time only.
      if (!granted) {
        s.asked++;
        if (s.refuse) {
          queueMicrotask(() => e.end('denied'));
          return { stop() {}, cancel() {} };
        }
        granted = true;
      }
      ears = e;
      s.listening = true;
      const done = (keep: boolean) => {
        if (ears !== e) return;
        ears = null;
        s.listening = false;
        if (!keep) return e.end();
        queueMicrotask(() => e.end());
      };
      return { stop: () => done(true), cancel: () => done(false) };
    },
    say(text, how, tell) {
      if (saying) s.finish();
      saying = tell;
      s.speaking = true;
      s.spoken.push({ text, rate: how.rate, ...(how.voice ? { voice: how.voice } : {}) });
      tell.word?.(0);
      return {
        stop() {
          if (saying !== tell) return;
          saying = null;
          s.speaking = false;
          tell.end(false);
        },
      };
    },
  };
}
