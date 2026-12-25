// The shells' speech, on the device (round 9, lane voice).
// - A computer's app: the shell hears (src-tauri/src/speech.rs: on a Mac the Speech framework with on-device
//   recognition required, on Windows SAPI's own in-process recogniser; Linux has none) and tells the page through the
//   `speech` event; the web view speaks with the system's voices.
// - Android: MainActivity's LumenSpeech (Speech.kt): the system's on-device recogniser and TextToSpeech's installed,
//   offline voices; it answers through window.__lumenSpeech.
import type { Caps, Ears, Hearing, Speech, VoiceInfo } from './speech';
import { localVoices, onVoices, webSay } from './web';
import type { Os, Why } from './words-voice';

const WHY: Why[] = ['none', 'online', 'download', 'denied', 'no-mic', 'not-built', 'no-voices'];
const why = (w: unknown): Why => (WHY.includes(w as Why) ? (w as Why) : 'none');
type Heard = { kind: 'part' | 'final' | 'level' | 'end'; text?: string; n?: number; why?: string };

function tell(ears: Ears, f: Heard, done: () => void) {
  if (f.kind === 'part') ears.part(f.text ?? '');
  else if (f.kind === 'final') ears.final(f.text ?? '');
  else if (f.kind === 'level') ears.level?.(f.n ?? 0);
  else {
    done();
    ears.end(f.why === 'denied' || f.why === 'no-mic' || f.why === 'failed' ? f.why : undefined);
  }
}

/** A computer's app. */
export function shell(): Speech {
  let off: (() => void) | null = null;
  return {
    async caps(local = false, language?: string): Promise<Caps> {
      const { invoke } = await import('@tauri-apps/api/core');
      let c: { os: Os; listen: string };
      try {
        c = await invoke<{ os: Os; listen: string }>('speech_caps', { local, lang: language || navigator.language || 'en-US' });
      } catch {
        c = { os: 'browser', listen: 'not-built' };
      }
      const list = await localVoices();
      return { os: c.os, listen: c.listen === 'yes' ? { ok: true } : { ok: false, why: why(c.listen) }, speak: list.length ? { ok: true, voices: list } : { ok: false, why: 'no-voices' } };
    },
    listen(ears, lang, hints = []): Hearing {
      let live = true;
      let starting = true;
      let requested = false;
      let released = false;
      const done = () => {
        live = false;
        off?.();
        off = null;
      };
      void (async () => {
        const [{ invoke }, { listen }] = await Promise.all([import('@tauri-apps/api/core'), import('@tauri-apps/api/event')]);
        if (!live) return;
        off?.();
        const u = await listen<Heard>('speech', (e) => live && tell(ears, e.payload, done));
        if (!live) return u();
        off = u;
        if (released) return tell(ears, { kind: 'end' }, done);
        requested = true;
        await invoke('speech_listen', { lang, hints });
        starting = false;
        if (live && released) await invoke('speech_stop');
      })().catch((e) => {
        if (live) tell(ears, { kind: 'end', why: typeof e === 'string' ? e : 'failed' }, done);
      });
      const ask = (c: string) => void import('@tauri-apps/api/core').then(({ invoke }) => invoke(c).catch(() => {}));
      return {
        stop: () => {
          released = true;
          if (live && !starting) ask('speech_stop');
        },
        cancel: () => {
          if (live && requested) ask('speech_cancel');
          if (live) tell(ears, { kind: 'end' }, done);
        },
      };
    },
    say: webSay,
    changed: onVoices,
  };
}

type Android = {
  caps(lang: string): void;
  playbackCaps?(): void;
  install?(lang: string): void;
  listen(lang: string, hints: string): void;
  finish(): void;
  cancel(): void;
  say(id: string, text: string, voice: string, rate: number): void;
  hush(): void;
};
type AndroidFrame = Heard | { kind: 'caps'; playbackOnly?: boolean; listen: string; speak: string; voices?: VoiceInfo[] } | { kind: 'installed'; ok: boolean } | { kind: 'said'; id: string; done: boolean } | { kind: 'word'; id: string; at: number };

/** Android: the shell's LumenSpeech, answering through window.__lumenSpeech. */
export function android(): Speech {
  const a = (window as unknown as { LumenSpeech: Android }).LumenSpeech;
  let ears: { e: Ears; done: () => void } | null = null;
  const systemWait = new Set<(c: Caps) => void>();
  const playbackWait = new Set<(c: Caps) => void>();
  let installWait: ((ok: boolean) => void) | null = null;
  const sayings = new Map<string, { word?(at: number): void; end(done: boolean): void }>();
  let n = 0;
  (window as unknown as { __lumenSpeech: (s: string) => void }).__lumenSpeech = (s: string) => {
    let f: AndroidFrame;
    try {
      f = JSON.parse(s);
    } catch {
      return;
    }
    if (f.kind === 'caps') {
      const c: Caps = { os: 'android', listen: f.listen === 'yes' ? { ok: true } : { ok: false, why: why(f.listen) }, speak: f.speak === 'yes' && f.voices?.length ? { ok: true, voices: f.voices } : { ok: false, why: why(f.speak === 'yes' ? 'no-voices' : f.speak) } };
      for (const settle of f.playbackOnly ? playbackWait : systemWait) settle({ ...c });
    } else if (f.kind === 'installed') {
      installWait?.(f.ok);
      installWait = null;
    } else if (f.kind === 'said') {
      const t = sayings.get(f.id);
      sayings.delete(f.id);
      t?.end(f.done);
    } else if (f.kind === 'word') sayings.get(f.id)?.word?.(f.at);
    else if (ears) tell(ears.e, f, ears.done);
  };
  return {
    caps: (local = false, language?: string) =>
      new Promise<Caps>((ok) => {
        // Broken/missing Android speech services must not block Whisper setup.
        const capsWait = local && a.playbackCaps ? playbackWait : systemWait;
        const settle = (caps: Caps) => {
          clearTimeout(timer);
          capsWait.delete(settle);
          ok(caps);
        };
        const timer = setTimeout(() => settle({ os: 'android', listen: { ok: false, why: 'none' }, speak: { ok: false, why: 'no-voices' } }), 4000);
        capsWait.add(settle);
        if (capsWait.size === 1) {
          if (local && a.playbackCaps) a.playbackCaps();
          else a.caps(language || navigator.language || 'en-US');
        }
      }),
    install: a.install
      ? (lang) =>
          new Promise<boolean>((ok) => {
            installWait = ok;
            a.install!(lang);
          })
      : undefined,
    listen(e, lang, hints = []) {
      const me = { e, done: () => ears === me && (ears = null) };
      ears = me;
      // r23-dictionary: as JSON, the one shape a JavascriptInterface takes a list in.
      a.listen(lang, JSON.stringify(hints));
      return {
        stop: () => a.finish(),
        cancel: () => {
          a.cancel();
          if (ears === me) tell(e, { kind: 'end' }, me.done);
        },
      };
    },
    say(text, how, t) {
      const id = 's' + ++n;
      for (const [k, old] of sayings) {
        sayings.delete(k);
        old.end(false);
      }
      sayings.set(id, t);
      a.say(id, text, how.voice ?? '', how.rate);
      return {
        stop() {
          if (!sayings.has(id)) return;
          sayings.delete(id);
          a.hush();
          t.end(false);
        },
      };
    },
  };
}
