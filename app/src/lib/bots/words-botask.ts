// R20-LUMIASK: the words of a bot's question card in its chat, and why an answer did not reach the bot. Every
// failure names what happened and what to do; never "That did not go through."
import { EngineError } from '../protocol/types';

export const WBA = {
  /** The card's label: the bot asks one question, or several on one card. */
  asks: (bot: string, n: number) => (n > 1 ? `${bot} asks ${n} questions` : `${bot} asks`),
  /** Under the card once answered. */
  youAnswered: 'You answered',
  skipped: (bot: string) => `You left it to ${bot}.`,
  carriesOn: (bot: string) => `${bot} carries on.`,
  /** The bot's message box while a question waits. */
  ownWords: (bot: string) => `Answer ${bot} in your own words…`,
  ownWordsNext: (bot: string, k: number, n: number) => `Answer question ${k} of ${n} for ${bot} in your own words…`,
  noWords: (bot: string) => `${bot}'s question takes one of its choices. Pick one above.`,
};

/** Why an answer to a bot's question did not reach it, in words. `parts`: how many questions the card asks. */
export function answerFailed(e: unknown, bot: string, parts = 1): string {
  const code = e instanceof EngineError ? e.code : 'internal';
  const msg = e instanceof Error ? e.message.trim() : '';
  if (code === 'conflict') return `${bot}'s question is no longer open. It was answered already, or ${bot}'s job ended. Nothing was sent.`;
  if (code === 'unavailable') {
    if (/can.t be reached|did not answer|link .*dropped/i.test(msg)) return msg;
    return `Lumen's engine can't be reached, so ${bot} didn't get your answer. Try again in a moment.`;
  }
  if (code === 'bad-request') {
    if (/several questions|one answer for each/i.test(msg)) return `${bot} asked ${parts} questions on this card. Answer each one, then send.`;
    if (/no such choice/i.test(msg)) return `That choice is no longer on ${bot}'s card. Pick again.`;
    if (/takes one choice/i.test(msg)) return `This question takes one choice only.`;
    if (/takes a choice/i.test(msg)) return WBA.noWords(bot);
    if (/choice or words/i.test(msg)) return `Pick a choice or write an answer first.`;
  }
  if (code === 'not-found') return `${bot}'s question is not on this computer any more. Nothing was sent.`;
  return msg ? `${bot} didn't get your answer: ${msg}` : `${bot} didn't get your answer, and Lumen's engine didn't say why. Try again.`;
}
