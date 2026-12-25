// Round 9, lane voice: the parts of voice that are plain functions. When her turn is over (src/lib/voice/turns.ts),
// her words or its own echo, dictated words at the caret, a reply made for the ear and cut into sentences
// (speech.ts), a call's span in a bot's chat (calls.ts), and the call's length as a clock (words-voice.ts).
import { describe, expect, it } from 'vitest';
import { PAUSE, interrupts, isEcho, joined, pauseFor, place } from '../src/lib/voice/turns';
import { sentences, speakable } from '../src/lib/voice/speech';
import { CallTurn, callSpans, inCall, saidIn } from '../src/lib/voice/calls';
import { clockOf, WV } from '../src/lib/voice/words-voice';
import type { Entry } from '../src/lib/protocol/types';

describe('when her turn is over', () => {
  it('waits briefly after a sentence, longer after words that lead on, and not at all for nothing', () => {
    expect(pauseFor('')).toBe(Infinity);
    expect(pauseFor('   ')).toBe(Infinity);
    expect(pauseFor('What needs me this morning?')).toBe(PAUSE.sentence);
    expect(pauseFor('Allow it.')).toBe(PAUSE.sentence);
    expect(pauseFor('What needs me')).toBe(PAUSE.plain);
    expect(pauseFor('Look at the relay and')).toBe(PAUSE.leadsOn);
    expect(pauseFor('Tell me um')).toBe(PAUSE.leadsOn);
    expect(pauseFor('First,')).toBe(PAUSE.leadsOn);
    expect(PAUSE.sentence).toBeLessThan(PAUSE.plain);
    expect(PAUSE.plain).toBeLessThan(PAUSE.leadsOn);
  });
  it('its own voice heard back is not her, and a cough is not enough to stop it', () => {
    const said = 'Two threads need you. Codex wants to run a command.';
    expect(isEcho('codex wants to run', said)).toBe(true);
    expect(isEcho('wait which one', said)).toBe(false);
    expect(interrupts('codex wants', said)).toBe(false);
    expect(interrupts('wait which one', said)).toBe(true);
    expect(interrupts('stop', said)).toBe(true);
    expect(interrupts('uh', said)).toBe(false);
    expect(interrupts('', said)).toBe(false);
  });
});

describe('dictated words at the caret', () => {
  it('puts a space where one is needed, none where it is not, and the caret after the words', () => {
    expect(place('', 'hello there', '')).toEqual({ text: 'hello there', caret: 11 });
    expect(place('Before that,', 'look', '')).toEqual({ text: 'Before that, look', caret: 17 });
    expect(place('Before that, ', 'look', '')).toEqual({ text: 'Before that, look', caret: 17 });
    expect(place('Fix ', 'the relay', 'tests')).toEqual({ text: 'Fix the relay tests', caret: 13 });
    expect(place('Fix ', 'the relay', '.')).toEqual({ text: 'Fix the relay.', caret: 13 });
    expect(place('Fix', '  ', ' it')).toEqual({ text: 'Fix it', caret: 3 });
    expect(joined(['one', 'two '], ' three')).toBe('one two three');
    expect(joined([], '')).toBe('');
  });
});

describe('a reply for the ear', () => {
  it('reads words, not marks: code is named, links and lists lose their marks', () => {
    const md = '**Two threads** need you:\n- `Fix relay` waits on a request.\n- See [the PR](https://github.com/x/y/pull/1).\n\n```sh\nrm -rf /\n```\nDone';
    const s = speakable(md);
    expect(s).not.toMatch(/[*`#[\]]/);
    expect(s).not.toContain('rm -rf');
    expect(s).not.toContain('https://');
    expect(s).toContain('There is code in the chat.');
    expect(s).toContain('Two threads need you');
    expect(s).toContain('See the PR');
    expect(s.endsWith('Done')).toBe(true);
  });
  it('says a bare link as a link, and cuts a long reply at a sentence with a word that the rest is written', () => {
    expect(speakable('Open https://example.com/a?b=1 now')).toBe('Open a link now');
    const long = 'This is a sentence. '.repeat(400);
    const s = speakable(long, 400);
    expect(s.length).toBeLessThan(460);
    expect(s.endsWith('The rest is in the chat.')).toBe(true);
  });
  it('cuts what is written so far into finished sentences and the rest', () => {
    expect(sentences('Two threads need you. Codex wants')).toEqual({ done: ['Two threads need you.'], rest: 'Codex wants' });
    expect(sentences('One? Two! Three.')).toEqual({ done: ['One?', 'Two!', 'Three.'], rest: '' });
    expect(sentences('No stop yet')).toEqual({ done: [], rest: 'No stop yet' });
    // A version number is not a sentence's end.
    expect(sentences('Server 3.1 is out')).toEqual({ done: [], rest: 'Server 3.1 is out' });
  });
});

describe("a call in a bot's chat", () => {
  const at = 1_795_000_000_000;
  const all: Entry[] = [
    { type: 'user', id: 'u0', at: at - 5_000, text: 'Before the call' },
    { type: 'user', id: 'u1', at: at + 1_000, text: 'What needs me?' },
    { type: 'agent', id: 'a1', at: at + 2_000, agentId: 'fake', state: 'done', text: '**Two** threads.', steps: [] },
    { type: 'notice', id: 'n1', at: at + 2_500, notice: 'bot-watch', bot: { botId: 'b', kind: 'parts', entryId: 'a1', threads: ['t1'] } },
    { type: 'notice', id: 'c1', at: at + 72_000, notice: 'bot-watch', bot: { botId: 'b', kind: 'call', since: at, seconds: 72 } },
    { type: 'user', id: 'u2', at: at + 80_000, text: 'After the call' },
  ] as Entry[];
  it('folds what was said between its start and its line into it, and nothing else', () => {
    const spans = callSpans(all);
    expect(spans).toEqual([[at, at + 72_000]]);
    expect(all.filter((e) => inCall(e, spans)).map((e) => e.id)).toEqual(['u1', 'a1', 'n1']);
    expect(saidIn(all, at, at + 72_000)).toEqual([
      { who: 'me', text: 'What needs me?', id: 'u1' },
      { who: 'bot', text: '**Two** threads.', id: 'a1' },
    ]);
    expect(inCall(all[0], [])).toBe(false);
  });
  it('says how long as a clock, and how much was said', () => {
    expect(clockOf(0)).toBe('0:00');
    expect(clockOf(8.9)).toBe('0:08');
    expect(clockOf(72)).toBe('1:12');
    expect(clockOf(3729)).toBe('1:02:09');
    expect(WV.callLine('1:12')).toBe('Call · 1:12');
    expect(WV.callWhat(1)).toBe('One thing said');
    expect(WV.callWhat(4)).toBe('4 things said');
  });
  it('says why in plain words, for each system', () => {
    expect(WV.why('online', 'android')).toMatch(/^This phone recognises speech only through a server/);
    expect(WV.why('none', 'linux')).toMatch(/^This computer has no speech recognition/);
    expect(WV.why('no-voices', 'mac')).toMatch(/^This Mac has no voice of its own/);
    for (const w of ['none', 'online', 'download', 'denied', 'no-mic', 'not-built', 'no-voices'] as const) expect(WV.why(w, 'windows')).not.toMatch(/[—(]/);
  });
});

describe('matching the spoken turn without comparing device clocks', () => {
  const user = (id: string): Entry => ({ type:'user', text:'Hello?', id, at: 3 });
  const reply = (id: string, text = 'Hi.'): Entry => ({type:'agent', id, at:1, agentId:'codex', state:'done', steps:[], text});
  it('ignores history, other channel work and late events from the previous turn', () => {
    const rows = [user('earlier'), reply('old')];
    const turn = new CallTurn(rows, 'Hello?');
    rows.push({...user('other'), via:'discord'} as Entry, reply('private'));
    expect(turn.answer(rows)).toBeUndefined();
    rows.push(user('new'), reply('correct'));
    expect(turn.answer(rows)?.id).toBe('correct');
  });
  it('follows the continuation after a question is answered', () => {
    const rows = [user('one'), {...reply('first'), goesOn: true} as Entry, user('choice'), reply('continued')];
    expect(new CallTurn([], 'Hello?').answer(rows)?.id).toBe('continued');
  });
  it('follows an empty handover but never reads a different user turn', () => {
    const turn = new CallTurn([], 'Hello?');
    const rows = [user('one'), reply('quick','')];
    expect(turn.answer(rows)?.id).toBe('quick');
    expect(turn.answer([...rows, user('different'), reply('unrelated')])?.id).toBe('quick');
    expect(turn.answer([...rows, reply('full')])?.id).toBe('full');
  });
});
