// Round 24, lane reply (docs/reports/R24-REPLY.md): a reply cut into parts in the order it happened (item 3), the
// sub-agents strip's words (item 15) and the scroll rule (item 4), alone.
import { describe, expect, it } from 'vitest';
import type { Step } from '../src/lib/protocol/types';
import { groupOpen, replyParts, safeCut, type ReplyPart } from '../src/lib/screens/steps/parts';
import { foldWords, jobOf, panelActivity, saidOf, stripTally, toneOf } from '../src/lib/screens/steps/strip';
import { subAgents } from '../src/lib/screens/steps/subagents';
import { afterScroll, sentNow } from '../src/lib/ui/follow';

const st = (id: string, kind: Step['kind'], textAt?: number, more: Partial<Step> = {}): Step => ({ id, kind, state: 'ok', startedAt: 1, ...(textAt !== undefined ? { textAt } : {}), ...more });
/** The parts as short words: t:<text>, s:<ids>, or the marker's kind. */
const show = (ps: ReplyPart[] | null) =>
  ps?.map((p) => (p.k === 'text' ? `t:${p.text}` : p.k === 'steps' ? `s:${p.steps.map((s) => s.id).join(',')}` : p.k));

describe('item 3: a reply cut into parts in the order it happened', () => {
  it('a reply with no places has no parts: it is drawn as before', () => {
    expect(replyParts('Hello there.', [st('a', 'read'), st('b', 'edit')])).toBeNull();
    expect(replyParts('', [])).toBeNull();
    // A plan alone with no place, the same.
    expect(replyParts('x', [], { has: true })).toBeNull();
  });

  it('words, the steps that came next, more words', () => {
    const text = 'First I read.Then I edited.';
    const ps = replyParts(text, [st('r1', 'read', 13), st('r2', 'read', 13), st('e1', 'edit', 27)]);
    expect(show(ps)).toEqual(['t:First I read.', 's:r1,r2', 't:Then I edited.', 's:e1']);
    expect(ps!.at(-1)).toMatchObject({ k: 'steps', last: true });
  });

  it('a step at 0 comes before any words, one at the end after all of them', () => {
    const ps = replyParts('Done.', [st('a', 'read', 0), st('b', 'run', 5)]);
    expect(show(ps)).toEqual(['s:a', 't:Done.', 's:b']);
  });

  it('places past the words are held to the end; a negative place to the start', () => {
    expect(show(replyParts('ab', [st('a', 'read', 99), st('b', 'read', -4)]))).toEqual(['s:b', 't:ab', 's:a']);
  });

  it('steps out of order go where their places say; equal places keep the order they were added', () => {
    const text = 'one two three';
    const ps = replyParts(text, [st('late', 'read', 7), st('early', 'read', 3), st('also-late', 'edit', 7)]);
    expect(show(ps)).toEqual(['t:one', 's:early', 't: two', 's:late,also-late', 't: three']);
  });

  it('cuts in UTF-16 units and never splits a character in two (an emoji, a flag, CJK)', () => {
    const text = 'Hé 🌍 読み';
    // "Hé 🌍" is 5 UTF-16 units (the globe is two).
    expect('Hé 🌍'.length).toBe(5);
    expect(show(replyParts(text, [st('a', 'read', 5)]))).toEqual(['t:Hé 🌍', 's:a', 't: 読み']);
    // A place inside the globe's two halves moves before it.
    expect(show(replyParts(text, [st('a', 'read', 4)]))).toEqual(['t:Hé ', 's:a', 't:🌍 読み']);
    expect(safeCut('a🌍', 2)).toBe(1);
    expect(safeCut('🇫🇷x', 3)).toBe(2);
  });

  it('a place inside a code fence moves to the fence\'s end, so the code is never cut in two', () => {
    const text = 'Look:\n```ts\nconst a = 1;\nconst b = 2;\n```\nAfter.';
    const inside = text.indexOf('const b');
    const ps = replyParts(text, [st('a', 'search', inside)]);
    expect(show(ps)).toEqual(['t:Look:\n```ts\nconst a = 1;\nconst b = 2;\n```\n', 's:a', 't:After.']);
    // An open fence while it streams: the place goes to the end of the words.
    expect(safeCut('x\n```\ncode', 7)).toBe('x\n```\ncode'.length);
  });

  it('the sub-agents strip where the first began, the reach cards where the first began, the plan where it began', () => {
    const text = 'Read it.Sending helpers.Planning.Done.';
    const steps = [
      st('r', 'read', 8),
      st('ag1', 'agent', 24, { state: 'running', detail: 'A' }),
      st('ag1k', 'read', undefined, { parent: 'ag1' }),
      st('ag2', 'agent', 30, { detail: 'B' }),
      st('far', 'agent', 33, { remote: { machineId: 'm', computer: 'PC', threadId: 't', agentId: 'claude', level: 'auto', state: 'working', at: 1, since: 1 } }),
    ];
    const ps = replyParts(text, steps, { has: true, at: 24 });
    expect(show(ps)).toEqual(['t:Read it.', 's:r', 't:Sending helpers.', 'agents', 'plan', 't:Planning.', 'reach', 't:Done.']);
    // Only one strip, however many helpers.
    expect(ps!.filter((p) => p.k === 'agents')).toHaveLength(1);
  });

  it('a plan with no place comes after everything, as before; a step with no place goes with the one before it', () => {
    const ps = replyParts('a b', [st('x', 'read', 1), st('y', 'read')], { has: true });
    expect(show(ps)).toEqual(['t:a', 's:x,y', 't: b', 'plan']);
  });

  it('streaming: a part above keeps its key and words as more comes; only the last grows', () => {
    const s1 = [st('r', 'read', 6)];
    const a = replyParts('Hello.', s1)!;
    const b = replyParts('Hello. More words', s1)!;
    const c = replyParts('Hello. More words and a step', [...s1, st('e', 'edit', 17)])!;
    expect(a[0]).toEqual(b[0]);
    expect(b[0]).toEqual(c[0]);
    expect(c[2]).toMatchObject({ k: 'text', key: b[2].key, text: ' More words' });
    expect(c.at(-1)).toMatchObject({ k: 'text', last: true, text: ' and a step' });
  });

  it('a spawn call and a reach start are not rows of the list (their cards show)', () => {
    const steps = [st('call', 'tool', 2, { title: 'mcp__lumen__spawn_agent' }), st('h', 'agent', 2, { thread: 't-h', detail: 'job' })];
    expect(show(replyParts('ab', steps))).toEqual(['t:ab', 'agents']);
  });

  // Round 26 (item 4): no group opens or folds by itself, working or not; only her choice opens one (round 24 opened
  // the newest while it worked).
  it('a group of steps is folded unless she opened it, while it works and after', () => {
    const ps = replyParts('a.b.', [st('x', 'read', 2), st('y', 'edit', 4)])!;
    expect(ps.filter((p) => p.k === 'steps').map((p) => p.key)).toEqual(['s:x', 's:y']);
    const mine: Record<string, boolean> = { 's:x': true };
    expect(groupOpen('s:x', (k) => mine[k])).toBe(true);
    expect(groupOpen('s:y', (k) => mine[k])).toBe(false);
    expect(groupOpen('s:y', () => undefined)).toBe(false);
  });
});

describe('item 15: the sub-agents strip', () => {
  const steps: Step[] = [
    st('a1', 'agent', 0, { title: 'Explore', detail: 'Find where the engine reads usage', answer: '**It reads** `used_pct`.\n\nMore.' }),
    st('a1k', 'think', undefined, { parent: 'a1', ms: 1000 }),
    st('a2', 'agent', 0, { state: 'running', title: 'general-purpose', detail: 'Check the meter' }),
    st('a2k', 'run', undefined, { parent: 'a2', state: 'running', command: 'npm test usage' }),
    st('a3', 'agent', 0, { state: 'failed', detail: 'Write tests', why: 'npm install was denied' }),
    st('a4', 'agent', 0, { state: 'stopped', why: 'Stopped with its turn' }),
    st('a5', 'agent', 0, { state: 'running', thread: 't-h', detail: 'Install it' }),
  ];
  const agents = subAgents(steps);

  it('the head: how each stands, a helper that waits for her apart from the ones at work', () => {
    expect(stripTally(agents, (s) => s.id === 'a5')).toEqual({ done: 1, working: 1, waits: 1, failed: 1, stopped: 1 });
    expect(toneOf(agents[0].step)).toBe('ok');
    expect(toneOf(agents[1].step)).toBe('run');
    expect(toneOf(agents[4].step, true)).toBe('asks');
  });

  it('each line: its job (or its name), then its answer in plain words, what it does now, or why it ended', () => {
    expect(jobOf(agents[0].step)).toBe('Find where the engine reads usage');
    expect(jobOf(agents[3].step)).toBe('Sub-agent');
    expect(saidOf(agents[0])).toBe('It reads used_pct.');
    expect(saidOf(agents[1])).toMatch(/npm test usage/);
    expect(saidOf(agents[2])).toBe('failed: npm install was denied');
    expect(saidOf(agents[3])).toBe('stopped: Stopped with its turn');
    expect(saidOf(agents[4], 'asks to run npm install')).toBe('waiting for you: asks to run npm install');
    expect(saidOf({ step: st('n', 'agent', 0, { state: 'running' }), kids: [] })).toBe('starting');
  });

  it('its steps, folded: one thought as the thought reads, more as their counts', () => {
    expect(foldWords(agents[0].kids)).toBe('Thought for 1s');
    expect(foldWords([st('r1', 'read', undefined, { path: 'a' }), st('r2', 'read', undefined, { path: 'b' })])).toBe('Read 2 files');
    expect(foldWords([])).toBe('No steps yet');
  });
});

describe('item 4: the scroll rule', () => {
  const f0 = { atEnd: true, left: false };
  it('her own scroll up, however small, stops the following', () => {
    expect(afterScroll(f0, { moved: -12, fromEnd: 12, hers: true, wasEndTop: false })).toEqual({ atEnd: false, left: true });
  });
  it('words that arrive after never pull her down: a scroll that is not hers keeps her where she is', () => {
    const away = { atEnd: false, left: true };
    expect(afterScroll(away, { moved: 0, fromEnd: 30, hers: false, wasEndTop: false })).toEqual(away);
  });
  it('her own way back down near the end follows again, and so does the very end', () => {
    expect(afterScroll({ atEnd: false, left: true }, { moved: 300, fromEnd: 20, hers: true, wasEndTop: false })).toEqual(f0);
    expect(afterScroll({ atEnd: false, left: true }, { moved: 0, fromEnd: 1, hers: false, wasEndTop: false })).toEqual(f0);
  });
  it('a scroll that is not hers never stops the following (the end moved, not her)', () => {
    expect(afterScroll(f0, { moved: -3, fromEnd: 120, hers: false, wasEndTop: true })).toEqual(f0);
    expect(afterScroll(f0, { moved: 0, fromEnd: 30, hers: false, wasEndTop: false })).toEqual(f0);
  });
  it('a row of hers that was not there before is a send; the first list never is', () => {
    const rows = [{ k: 'e', key: 'u1', mine: true }, { k: 'e', key: 'a1' }];
    expect(sentNow(null, rows)).toBe(false);
    expect(sentNow(new Set(['u1', 'a1']), rows)).toBe(false);
    expect(sentNow(new Set(['a1']), [rows[1], rows[0]])).toBe(true);
    expect(sentNow(new Set(['u1']), [...rows, { k: 'e', key: 'a2' }])).toBe(false);
    expect(sentNow(new Set(['u1', 'a1']), [...rows, { k: 'q', key: 'q9', mine: true }])).toBe(true);
    // Older pages above: her old messages coming in at the top are not a send.
    expect(sentNow(new Set(['u1', 'a1']), [{ k: 'e', key: 'u0', mine: true }, ...rows])).toBe(false);
    // Her message goes in before the rows that always end the list (the tail, her queue).
    const tail = [{ k: 'e', key: 'a1' }, { k: 'tail', key: 'tail' }, { k: 'q', key: 'q1', mine: true }];
    expect(sentNow(new Set(['a1', 'tail', 'q1']), [tail[0], { k: 'e', key: 'u2', mine: true }, tail[1], tail[2]])).toBe(true);
  });
});

it('shows the latest helper action, with pending questions above steers and steps', () => {
  const step = st('h', 'agent', 0, { thread: 'child', state: 'running' });
  const told = st('d', 'agent', 0, { told: 'child', title: 'Codex', detail: 'Try mobile too', startedAt: 2 });
  expect(panelActivity({step, kids: []}, undefined, told)).toBe('Told Codex: Try mobile too');
  expect(panelActivity({step, kids: []}, 'Approve?', told)).toContain('Approve?');
  expect(panelActivity({step, kids: []}, undefined, undefined, 'Reading files')).toBe('Reading files');
  const kids = [st('r', 'read', 0, { startedAt: 3, path: 'index.ts' })];
  expect(panelActivity({step, kids}, undefined, told)).toEqual(saidOf({step, kids}));
});
