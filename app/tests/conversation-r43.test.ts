import { afterEach, describe, expect, it, vi } from 'vitest';
import type { App } from '../src/lib/state/app.svelte';
import type { QuestionPending } from '../src/lib/protocol/types';
import { composerQuestion, setPage, advance, setWords } from '../src/lib/screens/cards/qstate.svelte';
import { answersWaiting, answerId } from '../src/lib/screens/thread/outwait';
import { retainedMessage } from '../src/lib/screens/thread/retained';
import { confirmResult } from '../src/lib/screens/thread/confirmation';
import { recentFirst, usedTool } from '../src/lib/screens/bar/recent-tools';

it('previews only the last message before an edit or undo boundary', () => {
  const entries = ['Kept', 'Edited', 'Later'].map((text, at) => ({ type:'user' as const, id:text, text, at }));
  expect(retainedMessage(entries, 'Edited')).toBe('Kept');
  expect(retainedMessage(entries, 'Kept')).toBeUndefined();
  expect(retainedMessage(entries, 'missing')).toBeUndefined();
});

describe('answer destination', () => {
  const question: QuestionPending = {
    id: 'audit-question', threadId: 'thread', at: 1, type: 'question', text: 'First?', choices: [], allowText: true,
    more: [{ text: 'Choose', choices: [{ id: 'yes', title: 'Yes' }], allowText: false }],
  };
  it('only offers Answer on a writable, unanswered page', async () => {
    setPage(question, 0);
    expect(composerQuestion(question, false)).toBe(question);
    expect(composerQuestion(question, true)).toBeUndefined();
    expect(composerQuestion(undefined, false)).toBeUndefined();
    setWords(question, 0, 'Ready');
    const warn = vi.fn();
    const app = { warn } as unknown as App;
    expect(await advance(app, 'thread', question)).toBe(true);
    expect(composerQuestion(question, false)).toBeUndefined();
    expect(await advance(app, 'thread', question)).toBe(false);
    expect(warn).toHaveBeenCalledOnce();
  });
});

it('only writes approval receipts for explicit decisions while the outbox sends', () => {
  const pending = [
    { id: 'pq-later', choiceId: 'c1' }, { id: 'text', text: 'Yes' }, { id: 'skip', skip: true },
    { id: 'card', answers: [] }, { id: 'allow', decision: 'allow' }, { id: 'deny', decision: 'deny' },
  ];
  const waitingIn = () => pending.map(params => ({
    sid: params.id, method: 'pending.answer', threadId: 't', state: 'sending' as const, params,
  }));
  expect(answersWaiting({ waitingIn }, 't').map(answerId)).toEqual(['allow', 'deny']);
});

describe('inline result and toast', () => {
  afterEach(() => vi.unstubAllGlobals());
  it.each([
    ['thread', 'answer', true, false],
    ['other', 'answer', true, true],
    ['thread', 'other', true, true],
    ['thread', 'answer', false, true],
    ['thread', 'merge', true, false],
  ] as const)('matches the result and checks occlusion (%s, %s, %s)', (thread, result, visible, show) => {
    const row = {
      dataset: { thread, confirmation: result },
      getBoundingClientRect: () => ({ left: 5, top: 5, right: 45, bottom: 25, width: 40, height: 20 }),
      contains: (el: object): boolean => el === row,
    };
    vi.stubGlobal('document', { querySelectorAll: () => [row], elementFromPoint: () => visible ? row : {} });
    vi.stubGlobal('innerWidth', 320);
    vi.stubGlobal('innerHeight', 640);
    vi.stubGlobal('requestAnimationFrame', (cb: FrameRequestCallback) => cb(0));
    const say = vi.fn();
    confirmResult({ say } as unknown as App, 'thread', result === 'merge' ? 'merge' : 'answer', 'Done');
    expect(say).toHaveBeenCalledTimes(show ? 1 : 0);
  });
});

it('promotes the last two tools only when offered and keeps the remaining order', () => {
  const items = ['files', 'preview', 'terminal', 'scripts'].map(id => ({ id }));
  for (const id of ['files', 'scripts', 'terminal', 'scripts']) usedTool(id);
  expect(recentFirst(items).map(t => t.id)).toEqual(['scripts', 'terminal', 'files', 'preview']);
  expect(recentFirst(items.slice(0, 2))).toEqual(items.slice(0, 2));
});
