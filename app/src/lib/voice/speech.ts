// The one seam between voice and whatever hears and speaks on this device (round 9, lane voice). Everything here stays
// on the device: a listener is used only where the system hears without a server, a voice only where it is the
// system's own (`localService`), and nothing is downloaded unless she presses the key that says so (`install`).
//
// Who does it, by platform (docs/reports/R9-VOICE.md has the whole table):
// - The stand-in (?speech=standin, or none and download to show those states): the checks' words in, what was spoken
//   recorded out. Headless Chromium on Linux has no microphone and no voices.
// - Android: the shell's own (MainActivity's LumenSpeech: the system's on-device recogniser and TextToSpeech).
// - A computer's app: the shell hears (speech.rs: a Mac's on-device Speech framework, Windows' own SAPI recogniser);
//   the web view speaks (WKWebView and WebView2 give the system's voices).
// - Anything else: the web view's own, only where it says it works on the device (`processLocally`).
import type { Os, Why } from './words-voice';

export interface VoiceInfo {
  id: string;
  name: string;
  lang: string;
}

export type Can<T = object> = ({ ok: true } & T) | { ok: false; why: Why };

export interface Caps {
  os: Os;
  listen: Can;
  speak: Can<{ voices: VoiceInfo[] }>;
}

/** What a hearing tells: words so far (`part`, the whole of what is heard since it began or since the last `final`),
 *  a stretch the recogniser has settled on (`final`), how loud it is (0 to 1), and that it ended. */
export interface Ears {
  /** Local decoding in progress. Every started phrase gets a final, even when empty. */
  activity?(): void;
  idle?(): void;
  part(text: string): void;
  final(text: string): void;
  level?(n: number): void;
  end(why?: 'denied' | 'no-mic' | 'failed'): void;
}

export interface Hearing {
  /** Stop listening and keep the words: the last `final` may come after. */
  stop(): void;
  /** Stop and drop what was not yet given. */
  cancel(): void;
}

export interface Saying {
  /** Called as each word starts, where the system tells (the index in the text). */
  word?(at: number): void;
  end(done: boolean): void;
}

export interface Speech {
  /** When using Whisper, skip probing the system recogniser. */
  caps(local?: boolean, language?: string): Promise<Caps>;
  /** `hints` (r23-dictionary): words the recogniser should expect while it listens, her dictionary's first; a
   *  platform without a way to take them ignores them. */
  listen(ears: Ears, lang: string, hints?: string[]): Hearing;
  say(text: string, how: { voice?: string; rate: number }, tell: Saying): { stop(): void };
  /** Where `listen` is `download`: fetches the system's on-device speech. Only from her key. */
  install?(lang: string): Promise<boolean>;
  /** Tells once when what `caps` would say may have changed (the system's voices came). */
  changed?(f: () => void): void;
}

let picked: Promise<Speech> | null = null;

/** The device's speech, chosen once. */
export function speech(): Promise<Speech> {
  picked ??= (async () => {
    const q = new URLSearchParams(location.search).get('speech');
    if (q === 'standin' || q === 'none' || q === 'download') return (await import('./standin')).standIn(q);
    const w = window as unknown as { LumenSpeech?: unknown; __TAURI_INTERNALS__?: unknown };
    if (w.LumenSpeech) return (await import('./native')).android();
    if (w.__TAURI_INTERNALS__) return (await import('./native')).shell();
    return (await import('./web')).web();
  })();
  return picked;
}

/** The language to hear and speak in: the device's own. */
export function lang(): string {
  return (typeof navigator !== 'undefined' && navigator.language) || 'en-US';
}

/** Words to the ear: a reply as it is read aloud. Code blocks are named, not read; links, marks and lists lose their
 *  marks; nothing longer than `max` characters. */
export function speakable(md: string, max = 4000): string {
  let t = md.replace(/\r/g, '');
  t = t.replace(/```[\s\S]*?(```|$)/g, ' There is code in the chat. ');
  t = t.replace(/!\[([^\]]*)\]\([^)]*\)/g, '$1');
  t = t.replace(/\[([^\]]+)\]\([^)]*\)/g, '$1');
  t = t.replace(/https?:\/\/\S+/g, 'a link');
  t = t.replace(/`([^`]+)`/g, '$1');
  t = t.replace(/^\s{0,3}#{1,6}\s+/gm, '');
  t = t.replace(/^\s*>\s?/gm, '');
  t = t.replace(/^\s*(?:[-*+]|\d+[.)])\s+/gm, '');
  t = t.replace(/^\s*\|.*\|\s*$/gm, '');
  t = t.replace(/(\*\*|__|\*|_|~~)(\S(?:[\s\S]*?\S)?)\1/g, '$2');
  t = t.replace(/[*_#>|`~]/g, '');
  // A line that ends without a stop is still a pause.
  t = t.replace(/([^.!?:;,\s])\s*\n+/g, '$1. ');
  t = t.replace(/\s+/g, ' ').trim();
  if (t.length > max) {
    const cut = t.slice(0, max);
    const at = Math.max(cut.lastIndexOf('. '), cut.lastIndexOf('? '), cut.lastIndexOf('! '));
    t = (at > max / 2 ? cut.slice(0, at + 1) : cut) + ' The rest is in the chat.';
  }
  return t;
}

/** The finished sentences at the start of `text` (each with its stop) and what is left, for reading a reply while it
 *  is still being written. */
export function sentences(text: string): { done: string[]; rest: string } {
  const done: string[] = [];
  const re = /[^.!?]*[.!?]+(?:["')\]]*)(?=\s|$)/g;
  let m: RegExpExecArray | null;
  let last = 0;
  while ((m = re.exec(text))) {
    if (!m[0].trim()) break;
    done.push(m[0].trim());
    last = re.lastIndex;
  }
  return { done, rest: text.slice(last).trim() };
}
