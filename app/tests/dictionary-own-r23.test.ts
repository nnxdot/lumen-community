// r23-dictionary: her own list (adding, changing, refusals), kept in the computer's settings by the MockEngine as
// lumen-engine keeps it and sent to every device; the app's dictation reads it; and the hints reach each platform's
// recogniser through its seam (the shells' command, Android's interface, the web view's phrases, the checks'
// stand-in). No microphone and no speech service: every platform is a stand-in here.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { flushSync } from 'svelte';
import fs from 'node:fs';
import path from 'node:path';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { EVENTS, METHODS, check } from '../src/lib/protocol/schema';
import type { EventFrame, Method, Params, Reply } from '../src/lib/protocol/types';
import { App } from '../src/lib/state/app.svelte';
import { setSettings } from '../src/lib/state/settings';
import { DICT_MAX, dropWord, putWord, soundsOf } from '../src/lib/voice/dictionary/own';
import { dictation } from '../src/lib/voice/dictionary/dictation';
import { biasWith } from '../src/lib/voice/web';

async function connected(opts = {}) {
  const e = new MockEngine(world('demo'), { still: true, speed: 0, ...opts });
  const events: EventFrame[] = [];
  e.listen((f) => events.push(f));
  await e.hello({ token: 't', client: { name: 'test', version: '0' } });
  await e.sync();
  const call = async <M extends Method>(m: M, p: Params<M>): Promise<Reply<M>> => {
    expect(check(METHODS[m].params, p, true), `${m} params`).toEqual([]);
    const r = await e.call(m, p);
    expect(check(METHODS[m].reply, r, true), `${m} reply`).toEqual([]);
    return r;
  };
  return { e, events, call };
}

describe('her list', () => {
  it('adds, changes and removes, each word once', () => {
    let r = putWord([], '  Certael ', 'sir tail,  sertel , Sir Tail, certael');
    expect(r).toEqual({ list: [{ word: 'Certael', sounds: ['sir tail', 'sertel'] }] });
    const list = 'list' in r ? r.list : [];
    r = putWord(list, 'Codex', '');
    expect('list' in r && r.list).toEqual([{ word: 'Certael', sounds: ['sir tail', 'sertel'] }, { word: 'Codex' }]);
    expect(putWord(list, 'certael', '')).toEqual({ refused: 'there' });
    // Changing a word in place may keep its own spelling.
    expect(putWord(list, 'CERTAEL', 'sir tale', 0)).toEqual({ list: [{ word: 'CERTAEL', sounds: ['sir tale'] }] });
    expect(dropWord([{ word: 'a' }, { word: 'b' }], 0)).toEqual([{ word: 'b' }]);
  });
  it('refuses what the engine would refuse', () => {
    expect(putWord([], '   ', '')).toEqual({ refused: 'empty' });
    expect(putWord([], 'x'.repeat(61), '')).toEqual({ refused: 'long' });
    expect(putWord([], 'Codex', 'a, b, c, d, e, f')).toEqual({ refused: 'many' });
    const full = Array.from({ length: DICT_MAX }, (_, i) => ({ word: `w${i}` }));
    expect(putWord(full, 'one more', '')).toEqual({ refused: 'full' });
    expect(soundsOf('co-decks, , code x', 'Codex')).toEqual(['co-decks', 'code x']);
  });
});

describe('kept on the computer, sent to every device', () => {
  it('settings.set keeps it, checked, and the settings event carries it', async () => {
    const { e, events, call } = await connected();
    expect((await e.sync()).engine.features).toContain('dictionary');
    const r = await call('settings.set', { dictionary: [{ word: ' Codex ', sounds: ['co-decks'] }, { word: 'codex', sounds: ['code x'] }, { word: 'Certael' }] });
    const want = [{ word: 'Codex', sounds: ['co-decks', 'code x'] }, { word: 'Certael' }];
    expect(r.settings.dictionary).toEqual(want);
    // Events wait behind the reply.
    await new Promise((ok) => setTimeout(ok, 5));
    const ev = events.filter((f) => f.event === 'settings').pop();
    expect(ev && check(EVENTS.settings, ev.data, true)).toEqual([]);
    expect((ev!.data as { settings: { dictionary?: unknown } }).settings.dictionary).toEqual(want);
    await expect(e.call('settings.set', { dictionary: [{ word: 'two\nlines' }] })).rejects.toThrow();
    expect((await call('settings.get', {})).settings.dictionary).toEqual(want);
    // Emptied: written no more.
    expect((await call('settings.set', { dictionary: [] })).settings.dictionary).toBeUndefined();
  });

  it('a phone connected to the computer changes it, and dictation there uses it', async () => {
    const eng = new MockEngine(world('demo'), { still: true, speed: 0, client: true });
    const app = new App(eng);
    await app.connect();
    flushSync();
    expect(app.has('dictionary')).toBe(true);
    expect(await setSettings(app, { dictionary: [{ word: 'Certael', sounds: ['sir tail'] }] })).toBe(true);
    expect(app.settings?.dictionary).toEqual([{ word: 'Certael', sounds: ['sir tail'] }]);
    const d = dictation(app, null);
    expect(d.hints[0]).toBe('Certael');
    expect(d.correct('open the sir tail project')).toBe('open the Certael project');
    // What the computer sent: its agents and their models are known on the phone.
    expect(d.entries.some((x) => x.kind === 'model')).toBe(true);
    expect(d.correct('ask open code')).toBe('ask OpenCode');
    app.dispose();
  });
});

(globalThis as unknown as { window?: unknown }).window ??= globalThis;
describe('the hints reach each recogniser', () => {
  afterEach(() => {
    vi.doUnmock('@tauri-apps/api/core');
    vi.doUnmock('@tauri-apps/api/event');
    vi.resetModules();
    delete (window as unknown as { LumenSpeech?: unknown }).LumenSpeech;
  });
  const ears = { part() {}, final() {}, end() {} };

  it('a computer app: speech_listen with the hints', async () => {
    const calls: [string, unknown][] = [];
    vi.doMock('@tauri-apps/api/core', () => ({ invoke: async (c: string, a: unknown) => void calls.push([c, a]) }));
    vi.doMock('@tauri-apps/api/event', () => ({ listen: async () => () => {} }));
    const { shell } = await import('../src/lib/voice/native');
    shell().listen(ears, 'en-US', ['Codex', 'Opus 5.5']);
    await vi.waitFor(() => expect(calls).toContainEqual(['speech_listen', { lang: 'en-US', hints: ['Codex', 'Opus 5.5'] }]));
  });

  it('Android: LumenSpeech.listen with the hints as JSON', async () => {
    const got: unknown[][] = [];
    (window as unknown as { LumenSpeech: unknown }).LumenSpeech = { listen: (...a: unknown[]) => got.push(a), caps() {}, finish() {}, cancel() {}, say() {}, hush() {} };
    const { android } = await import('../src/lib/voice/native');
    android().listen(ears, 'en-GB', ['Lumi']);
    expect(got).toEqual([['en-GB', '["Lumi"]']]);
  });

  it('the web view: phrases where it has them, nothing where it has not', () => {
    class Phrase {
      constructor(
        readonly phrase: string,
        readonly boost: number,
      ) {}
    }
    const r = { phrases: [] as object[] };
    biasWith(r, ['Codex']);
    expect(r.phrases).toEqual([]);
    (globalThis as unknown as { SpeechRecognitionPhrase?: unknown }).SpeechRecognitionPhrase = Phrase;
    biasWith(r, ['Codex', 'Lumi']);
    expect(r.phrases).toEqual([new Phrase('Codex', 2), new Phrase('Lumi', 2)]);
    const old = {};
    biasWith(old, ['Codex']);
    expect(old).toEqual({});
    delete (globalThis as unknown as { SpeechRecognitionPhrase?: unknown }).SpeechRecognitionPhrase;
  });
});

// Sam (2026-12-03): themes cover every new screen. The files this lane added or changed carry no colour of their own.
const ROOT = path.join(__dirname, '../src/lib');
const FILES = ['voice/DictionarySettings.svelte', 'voice/VoiceSettings.svelte', 'voice/words-dictionary.ts', 'voice/dictionary/dictation.ts', 'voice/dictionary/own.ts', 'voice/dictionary/words.ts', 'voice/dictionary/correct.ts', 'voice/dictionary/spoken.ts', 'voice/DictateKey.svelte'];
const NAMED = 'white|black|red|green|blue|yellow|orange|purple|gray|grey|silver|navy|teal|maroon|olive|lime|aqua|fuchsia|pink|brown|gold';
const LITERALS = [/#[0-9a-fA-F]{3,8}\b(?![\w-])/, /\b(?:rgba?|hsla?|oklch|oklab|lab|lch|hwb)\(/, new RegExp(`(?:color|background(?:-color)?|border(?:-[a-z]+)?|fill|stroke|outline(?:-color)?)\\s*:\\s*[^;]*\\b(?:${NAMED})\\b`, 'i')];
const strip = (s: string) => s.replace(/\/\*[\s\S]*?\*\//g, '').replace(/<!--[\s\S]*?-->/g, '').replace(/(^|[^:])\/\/.*$/gm, '$1');
describe('no colour literal in what the dictionary added', () => {
  for (const f of FILES)
    it(f, () => {
      const lines = strip(fs.readFileSync(path.join(ROOT, f), 'utf8')).split('\n');
      expect(lines.map((l, i) => [i + 1, l] as const).filter(([, l]) => LITERALS.some((r) => r.test(l))).map(([n, l]) => `${f}:${n}: ${l.trim()}`)).toEqual([]);
    });
  it('voice.css: the dictionary rules', () => {
    const css = fs.readFileSync(path.join(ROOT, 'voice/voice.css'), 'utf8');
    const part = strip(css.slice(css.indexOf('r23-dictionary')));
    expect(part.split('\n').filter((l) => LITERALS.some((r) => r.test(l)))).toEqual([]);
    expect(part).not.toMatch(/border-radius:\s*\d/);
  });
});
