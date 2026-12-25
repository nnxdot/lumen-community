// r23-dictionary: the word list (sources, bounds, each word once), the hints, and the correction pass (what is heard
// and what is written, and what must not change).
import { describe, expect, it } from 'vitest';
import { buildWords, hintsOf, namesIn, sayable, LIMITS, TOTAL, HINTS, AGENT_NAMES, type Sources } from '../src/lib/voice/dictionary/words';
import { correct, matcher } from '../src/lib/voice/dictionary/correct';
import { pieces, raws, sound } from '../src/lib/voice/dictionary/spoken';

const NOW = Date.UTC(2026, 11, 4);
const DAY = 86_400_000;

function sources(over: Partial<Sources> = {}): Sources {
  return {
    own: [{ word: 'Certael', sounds: ['sir tail'] }, { word: 'Codex', sounds: ['co-decks'] }],
    agents: [
      { name: 'Claude Code', models: [{ name: 'Opus 5.5' }, { name: 'Sonnet 5.5' }, { name: 'Fable 5.2' }] },
      { name: 'Codex', models: [{ name: 'GPT-6.2 Sol' }, { name: 'GPT-4o' }, { name: 'o3' }] },
      { name: 'OpenCode', models: [{ name: 'Gemini 2.5 Pro' }] },
    ],
    bots: [{ name: 'Lumi' }, { name: 'Redfox' }],
    machines: [{ name: 'Mac mini' }, { name: 'workpc' }],
    projects: [{ name: 'Lumen', branch: 'main' }, { name: 'lumen-next', branch: 'remake/tauri-rust' }, { name: 'Website' }],
    threads: [
      { title: 'Fix the iPad pointer in OpenCode rows', branch: 'remake/r23-dictionary', updatedAt: NOW - DAY },
      { title: 'Old work on Wysi727', branch: 'old-branch', updatedAt: NOW - 40 * DAY },
      { title: 'fix login', worktree: { branch: 'fix-login' }, updatedAt: NOW - 2 * DAY },
    ],
    files: ['src/speech_mac.rs', 'README.md', 'app/src/lib/voice/DictateKey.svelte'],
    now: NOW,
    ...over,
  };
}

const list = buildWords(sources());
const m = matcher(list);
const fix = (s: string) => correct(s, m);

describe('the word list', () => {
  it('takes every source, her words first, each word once', () => {
    const words = list.map((e) => e.word);
    expect(list[0]).toEqual({ word: 'Certael', kind: 'own', sounds: ['sir tail'] });
    expect(list[1]).toEqual({ word: 'Codex', kind: 'own', sounds: ['co-decks'] });
    for (const w of ['Claude Code', 'OpenCode', 'Lumi', 'Redfox', 'Opus 5.5', 'GPT-6.2 Sol', 'Mac mini', 'workpc', 'lumen-next', 'Inbox', 'Full access', 'remake/r23-dictionary', 'speech_mac.rs', 'DictateKey.svelte', 'iPad'])
      expect(words, w).toContain(w);
    expect(words.filter((w) => w.toLowerCase() === 'codex')).toHaveLength(1);
    // Every agent Lumen runs is known even on a phone that has not seen it.
    for (const a of AGENT_NAMES) expect(words).toContain(a);
  });
  it('reads only the last three weeks of threads', () => {
    const words = list.map((e) => e.word);
    expect(words).not.toContain('old-branch');
    expect(words).not.toContain('Wysi727');
    expect(words).toContain('fix-login');
  });
  it('finds names in titles, not everyday words', () => {
    expect(namesIn('Fix the iPad pointer in OpenCode rows')).toEqual(['iPad', 'OpenCode']);
    expect(namesIn('Make r23 work with Certael today')).toEqual(['r23', 'Certael']);
    expect(namesIn('Please Check The Inbox')).toEqual([]);
  });
  it('is bounded by kind and in all', () => {
    const many = sources({
      agents: [{ name: 'OpenCode', models: Array.from({ length: 500 }, (_, i) => ({ name: `Model ${i}` })) }, { name: 'Codex', models: [{ name: 'GPT-6.2 Sol' }] }],
      threads: Array.from({ length: 2000 }, (_, i) => ({ title: `Thread Zeta${i}`, branch: `b/${i}`, updatedAt: NOW - i * 1000 })),
      files: Array.from({ length: 500 }, (_, i) => `f${i}.ts`),
      own: Array.from({ length: 300 }, (_, i) => ({ word: `Own${i}` })),
    });
    const l = buildWords(many);
    expect(l.length).toBeLessThanOrEqual(TOTAL);
    for (const k of Object.keys(LIMITS) as (keyof typeof LIMITS)[]) expect(l.filter((e) => e.kind === k).length, k).toBeLessThanOrEqual(LIMITS[k]);
    // One agent's long catalogue does not crowd out another's models.
    expect(l.map((e) => e.word)).toContain('GPT-6.2 Sol');
    expect(l.filter((e) => e.kind === 'own')).toHaveLength(300);
  });
  it('gives a recogniser short hints, her words first, at most a hundred', () => {
    const h = hintsOf(list);
    expect(h.length).toBeLessThanOrEqual(HINTS);
    expect(h.slice(0, 2)).toEqual(['Certael', 'Codex']);
    expect(h).toContain('remake r23 dictionary');
    expect(h).toContain('speech mac dot rs');
    expect(h.every((x) => x.length <= 40)).toBe(true);
    expect(hintsOf(buildWords(sources({ own: Array.from({ length: 300 }, (_, i) => ({ word: `Own${i}` })) })))).toHaveLength(HINTS);
    expect(sayable('Opus 5.5')).toBe('Opus 5.5');
    expect(sayable('OpenCode')).toBe('OpenCode');
  });
});

describe('spoken forms', () => {
  it('reads numbers, points and letters said one by one', () => {
    const t = (s: string) => pieces(raws(s)).map((p) => p.t);
    expect(t('opus five point five')).toEqual(['opus', '5', '.', '5']);
    expect(t('GPT 6.2 Sol')).toEqual(['gpt', '6', '.', '2', 'sol']);
    expect(t('g p t twenty one')).toEqual(['gpt', '21']);
    expect(t('speech mac dot rs')).toEqual(['speech', 'mac', 'dot', 'rs']);
    expect(t('co-decks')).toEqual(['co', 'decks']);
  });
  it('hears sound-alikes', () => {
    expect(sound('codecks')).toBe(sound('codex'));
    expect(sound('loomy')).toBe(sound('lumi'));
    expect(sound('soul')).toBe(sound('sol'));
    expect(sound('lama')).not.toBe(sound('lumi'));
  });
});

describe('the correction', () => {
  const heard: [string, string][] = [
    ['ask open code to fix it', 'ask OpenCode to fix it'],
    ['use opus five point five for this', 'use Opus 5.5 for this'],
    ['use opus 5 point 5', 'use Opus 5.5'],
    ['co-decks please', 'Codex please'],
    ['co decks, then stop', 'Codex, then stop'],
    ['code x is done', 'Codex is done'],
    ['hey lumi', 'hey Lumi'],
    ['hey loomy what is left', 'hey Lumi what is left'],
    ['switch to gpt six point two sol', 'switch to GPT-6.2 Sol'],
    ['switch to GPT 6.2 soul.', 'switch to GPT-6.2 Sol.'],
    ['try g p t four oh', 'try GPT-4o'],
    ['anti gravity can do it', 'Antigravity can do it'],
    ['let claude code look', 'let Claude Code look'],
    ['open the sir tail project', 'open the Certael project'],
    ['check out remake r23 dictionary', 'check out remake/r23-dictionary'],
    ['open speech mac dot rs', 'open speech_mac.rs'],
    ['ask red fox about it', 'ask Redfox about it'],
    ['run it on work pc', 'run it on workpc'],
    ['ask codex and open code', 'ask Codex and OpenCode'],
    ['(lumi) said so', '(Lumi) said so'],
    ['open code. Then stop', 'OpenCode. Then stop'],
  ];
  for (const [h, w] of heard) it(`"${h}" → "${w}"`, () => expect(fix(h)).toBe(w));

  const same = [
    'move the cursor to the left',
    'the inbox is empty',
    'open the code in a new tab',
    'I like pi a lot',
    'look at `open code` here',
    'edit src/open/code.ts now',
    'see https://open.code/x please',
    'five point five percent',
    'the cloud is down',
    'merge into the main branch',
    'a llama ate the grass',
    'fix login before lunch',
    'full access is on',
    'open. Code it now',
    'code, x and y',
    'deploy the website',
    'call me at five',
    'needs you now',
    'muse about it',
    '',
  ];
  for (const s of same) it(`"${s}" stays`, () => expect(fix(s)).toBe(s));

  it('keeps a word she already wrote right, and does nothing with an empty list', () => {
    expect(fix('OpenCode and Codex')).toBe('OpenCode and Codex');
    expect(correct('open code', matcher([]))).toBe('open code');
  });
});
