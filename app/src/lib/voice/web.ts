// The web view's own speech, kept on the device: the system's voices only (`localService`), and the web view's
// recogniser only where it says it hears on the device (`processLocally`, with `available` saying so). A recogniser
// that would send her voice to a server (Chrome's and Edge's by default, Safari's) is never used. Where on-device
// speech can be downloaded, only `install`, from her key, fetches it.
import type { Caps, Ears, Hearing, Speech, VoiceInfo } from './speech';
import type { Os } from './words-voice';
import { iPadWebView } from '../platform';

type Rec = {
  lang: string;
  continuous: boolean;
  interimResults: boolean;
  processLocally?: boolean;
  start(): void;
  stop(): void;
  abort(): void;
  onresult: ((e: { resultIndex: number; results: ArrayLike<ArrayLike<{ transcript: string }> & { isFinal: boolean }> }) => void) | null;
  onerror: ((e: { error: string }) => void) | null;
  onend: (() => void) | null;
};
type RecClass = {
  new (): Rec;
  available?(o: { langs: string[]; processLocally: boolean }): Promise<string>;
  install?(o: { langs: string[]; processLocally: boolean }): Promise<boolean>;
};

/** r23-dictionary: the web view's contextual biasing (`SpeechRecognition.phrases`, Chrome's on-device recogniser),
 *  where it has it; elsewhere nothing. A recogniser that refuses them still hears. */
export function biasWith(r: object, hints: string[]) {
  const Phrase = (globalThis as unknown as { SpeechRecognitionPhrase?: new (p: string, boost?: number) => object }).SpeechRecognitionPhrase;
  if (!Phrase || !hints.length || !('phrases' in r)) return;
  try {
    (r as { phrases: object[] }).phrases = hints.map((h) => new Phrase(h, 2));
  } catch {
    /* not taken: the correction after still helps */
  }
}

function recClass(): RecClass | null {
  const w = window as unknown as { SpeechRecognition?: RecClass; webkitSpeechRecognition?: RecClass };
  return w.SpeechRecognition ?? w.webkitSpeechRecognition ?? null;
}

/** On-device only: the recogniser can be told to process locally, and says it can for this language. */
async function hears(lang: string): Promise<Caps['listen']> {
  const R = recClass();
  if (!R) return { ok: false, why: 'none' };
  if (typeof R.available !== 'function' || !('processLocally' in R.prototype)) return { ok: false, why: 'online' };
  try {
    const a = await R.available({ langs: [lang], processLocally: true });
    if (a === 'available') return { ok: true };
    if (a === 'downloadable' || a === 'downloading') return { ok: false, why: 'download' };
  } catch {
    /* an older form of the call */
  }
  return { ok: false, why: 'none' };
}

/** The system's own voices as they are now. They may come a moment after the page starts: `onVoices` hears it, with
 *  no timer. */
function voices(): Promise<SpeechSynthesisVoice[]> {
  const ss = typeof speechSynthesis === 'undefined' ? null : speechSynthesis;
  return Promise.resolve(ss ? ss.getVoices() : []);
}

/** The system's voices changed (they came, or one was installed): once. */
export function onVoices(f: () => void) {
  if (typeof speechSynthesis === 'undefined') return;
  speechSynthesis.addEventListener('voiceschanged', f, { once: true });
}

function os(): Os {
  const u = navigator.userAgent;
  if (/iPhone|iPad/.test(u) || iPadWebView()) return 'ios';
  if (/Android/.test(u)) return 'android';
  if (/Mac/.test(u)) return 'mac';
  if (/Windows/.test(u)) return 'windows';
  if (/Linux/.test(u)) return 'linux';
  return 'browser';
}

/** The system's voices that are its own, as the voice picker lists them. */
export async function localVoices(): Promise<VoiceInfo[]> {
  return (await voices()).filter((v) => v.localService).map((v) => ({ id: v.voiceURI || v.name, name: v.name, lang: v.lang }));
}

/** Speaking with the web view's voices (used by the shells too). */
export function webSay(text: string, how: { voice?: string; rate: number }, tell: { word?(at: number): void; end(done: boolean): void }) {
  const ss = speechSynthesis;
  const u = new SpeechSynthesisUtterance(text);
  const all = ss.getVoices().filter((v) => v.localService);
  const v = (how.voice && all.find((x) => (x.voiceURI || x.name) === how.voice)) || all.find((x) => x.default) || all[0];
  // A voice that is not the system's own is never used: with none, nothing is said.
  if (!v) {
    queueMicrotask(() => tell.end(false));
    return { stop() {} };
  }
  u.voice = v;
  u.lang = v.lang;
  u.rate = how.rate;
  let over = false;
  const end = (done: boolean) => {
    if (over) return;
    over = true;
    tell.end(done);
  };
  u.onboundary = (e) => e.name === 'word' && tell.word?.(e.charIndex);
  u.onend = () => end(true);
  u.onerror = () => end(false);
  ss.cancel();
  ss.speak(u);
  return {
    stop() {
      if (over) return;
      ss.cancel();
      end(false);
    },
  };
}

export async function webCaps(lang: string): Promise<Caps> {
  const list = await localVoices();
  return { os: os(), listen: await hears(lang), speak: list.length ? { ok: true, voices: list } : { ok: false, why: 'no-voices' } };
}

/** Hearing with the web view's recogniser, on the device. */
export function webListen(ears: Ears, lang: string, hints: string[] = []): Hearing {
  const R = recClass()!;
  const r = new R();
  r.lang = lang;
  biasWith(r, hints);
  r.continuous = true;
  r.interimResults = true;
  r.processLocally = true;
  let ended = false;
  let dropped = false;
  r.onresult = (e) => {
    if (dropped) return;
    let live = '';
    for (let i = e.resultIndex; i < e.results.length; i++) {
      const x = e.results[i];
      if (x.isFinal) ears.final(x[0].transcript.trim());
      else live += x[0].transcript;
    }
    if (live.trim()) ears.part(live.trim());
  };
  r.onerror = (e) => {
    if (ended) return;
    ended = true;
    ears.end(e.error === 'not-allowed' || e.error === 'service-not-allowed' ? 'denied' : e.error === 'audio-capture' ? 'no-mic' : e.error === 'aborted' || e.error === 'no-speech' ? undefined : 'failed');
  };
  r.onend = () => {
    if (ended) return;
    ended = true;
    ears.end();
  };
  try {
    r.start();
  } catch {
    queueMicrotask(() => r.onerror?.({ error: 'failed' }));
  }
  return {
    stop: () => r.stop(),
    cancel: () => {
      dropped = true;
      r.abort();
    },
  };
}

export function web(): Speech {
  return {
    caps: (_, language) => webCaps(language || navigator.language || 'en-US'),
    changed: onVoices,
    listen: webListen,
    say: webSay,
    async install(lang) {
      const R = recClass();
      try {
        return !!(await R?.install?.({ langs: [lang], processLocally: true }));
      } catch {
        return false;
      }
    },
  };
}
