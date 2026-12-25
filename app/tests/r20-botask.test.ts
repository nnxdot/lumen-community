// R20-LUMIASK: a bot's question in its chat. Redfox pressed a choice on Lumi's card four times and was told "That did
// not go through.": the card asked two questions, the chat drew only the first, and its key sent one choice, which the
// engine refuses on a card of several. Now the chat draws the thread's card (every question) and sends every answer
// at once through the bot (`via`), words typed in the bot's box answer the question in view, and a failure says why.
import { describe, expect, it } from 'vitest';
import { EngineError } from '../src/lib/protocol/types';
import type * as P from '../src/lib/protocol/types';
import { advance, cardOf, choose, setWords, skip, type AnswerVia } from '../src/lib/screens/cards/qstate.svelte';
import { Bots } from '../src/lib/bots/bots.svelte';
import { answerFailed } from '../src/lib/bots/words-botask';
import { W } from '../src/lib/words';

let n = 0;
/** Lumi's card as Claude Code's AskUserQuestion makes it: two questions, the second in `more`. */
function card(): P.QuestionPending {
  n += 1;
  return {
    type: 'question',
    id: `q-${n}`,
    threadId: 't-lumi',
    at: 1,
    text: 'What should I merge into main on DEMOServer?',
    choices: [
      { id: 'c0', title: 'Commit all + merge animate' },
      { id: 'c1', title: 'Merge committed only' },
    ],
    allowText: true,
    multi: false,
    more: [{ text: 'Delete the branch after?', header: 'Branch', choices: [{ id: 'c0', title: 'Yes' }, { id: 'c1', title: 'No' }], allowText: true, multi: false }],
  } as P.QuestionPending;
}

/** The App a bot's card needs: no shells (a bot's conversation is never listed), what it warns. */
function fakeApp(answer: (p: unknown) => Promise<void> = async () => {}) {
  const warned: string[] = [];
  const sent: unknown[] = [];
  const app = {
    shells: new Map(),
    engine: { pendingAnswer: async (p: unknown) => (sent.push(p), answer(p)), listen: () => () => {}, onStatus: () => () => {} },
    agentName: () => 'Claude Code',
    warn: (t: string) => warned.push(t),
    fail: () => warned.push(W.failedAction),
    say: () => {},
  };
  return { app: app as never, warned, sent };
}

const lumi = { id: 'b-1', name: 'Lumi', threadId: 't-lumi' } as P.Bot;

describe('a bot question card of two questions', () => {
  it('sends both answers at once, after the second choice, through the bot', async () => {
    const { app, sent, warned } = fakeApp();
    const b = new Bots(app);
    const pd = card();
    const via = b.via(lumi);
    await choose(app, lumi.threadId, pd, 0, 'c0', via);
    expect(sent).toEqual([]); // on to the second question, nothing sent yet
    expect(cardOf(pd).page).toBe(1);
    expect(await choose(app, lumi.threadId, pd, 1, 'c1', via)).toBe(true);
    expect(sent).toEqual([{ id: pd.id, answers: [{ choiceIds: ['c0'] }, { choiceIds: ['c1'] }] }]);
    expect(warned).toEqual([]);
    // The card then shows what was answered.
    expect(b.answered).toMatchObject({ threadId: 't-lumi', skipped: false });
    expect(b.answered?.words).toBe('What should I merge into main on DEMOServer?: Commit all + merge animate; Branch: No');
  });

  it('takes words typed in the bot box for the question in view', async () => {
    const { app, sent } = fakeApp();
    const b = new Bots(app);
    const pd = card();
    const via = b.via(lumi);
    setWords(pd, 0, 'only the animate branch');
    await advance(app, lumi.threadId, pd, via);
    setWords(pd, 1, 'keep it');
    expect(await advance(app, lumi.threadId, pd, via)).toBe(true);
    expect(sent).toEqual([{ id: pd.id, answers: [{ text: 'only the animate branch' }, { text: 'keep it' }] }]);
  });

  it('Skip leaves it to the bot', async () => {
    const { app, sent } = fakeApp();
    const b = new Bots(app);
    const pd = card();
    await skip(app, lumi.threadId, pd, b.via(lumi));
    expect(sent).toEqual([{ id: pd.id, skip: true }]);
    expect(b.answered?.skipped).toBe(true);
  });

  it('says why in words when the answer cannot reach the bot, and keeps the card', async () => {
    const { app, warned } = fakeApp(async () => {
      throw new EngineError('conflict', 'already answered or withdrawn');
    });
    const b = new Bots(app);
    const pd = card();
    const via: AnswerVia = b.via(lumi);
    await choose(app, lumi.threadId, pd, 0, 'c1', via);
    expect(await choose(app, lumi.threadId, pd, 1, 'c0', via)).toBe(false);
    expect(warned).toEqual(["Lumi's question is no longer open. It was answered already, or Lumi's job ended. Nothing was sent."]);
    expect(b.answered).toBeNull();
    expect(cardOf(pd).picks).toEqual([['c1'], ['c0']]);
  });
});

describe('why an answer did not reach a bot', () => {
  it('never says "That did not go through."', () => {
    const cases: [EngineError, string][] = [
      [new EngineError('bad-request', 'this card asks several questions: answer each in answers'), 'Lumi asked 2 questions on this card. Answer each one, then send.'],
      [new EngineError('bad-request', 'no such choice'), "That choice is no longer on Lumi's card. Pick again."],
      [new EngineError('unavailable', 'DEMOServer can’t be reached: the link dropped 2 minutes ago. Nothing was sent.'), 'DEMOServer can’t be reached: the link dropped 2 minutes ago. Nothing was sent.'],
      [new EngineError('unavailable', 'closed'), "Lumen's engine can't be reached, so Lumi didn't get your answer. Try again in a moment."],
      [new EngineError('internal', 'the run is gone'), "Lumi didn't get your answer: the run is gone"],
    ];
    for (const [e, want] of cases) {
      const said = answerFailed(e, 'Lumi', 2);
      expect(said).toBe(want);
      expect(said).not.toBe(W.failedAction);
    }
    expect(answerFailed(new Error(''), 'Lumi')).not.toBe(W.failedAction);
  });
});
