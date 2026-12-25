// Round 9, lane cards: what the person does on the cards that wait on them, beside the App's own allow, deny and
// answer. A question card's state (its page, what is picked on each question, the words typed) lives here by the
// pending's id, so the keyboard, the detail, a phone's page and the card in the thread all show the same thing.
// The secret's value never comes here: it stays in its field until it is sent.
import { SvelteMap } from 'svelte/reactivity';
import type * as P from '../../protocol/types';
import type { App } from '../../state/app.svelte';
import { accessName } from '../../words';
import { WK } from '../../words-cards';
import { told } from '../../state/cards-req.svelte';
export { allowAll, denyWith, openAgentSettings } from '../../state/cards-req.svelte';

/** R20-LUMIASK: where a card's answer goes when the card is not a listed thread's (a bot's chat, whose conversation
 *  the engine never lists, so it has no shell here): every answer of the card at once, or Skip. True once sent. */
export interface AnswerVia {
  name: string;
  answer(pd: P.QuestionPending, p: { answers: P.QuestionAnswer[] } | { skip: true }, words: string): Promise<boolean>;
}

export interface QCard {
  page: number;
  picks: string[][];
  words: string[];
  files?: string[][];
  labels?: Record<string,string>;
  uploading?: boolean;
}

const cards = new SvelteMap<string, QCard>();

/** Every question of a card: the first, then `more`. */
export function partsOf(pd: P.QuestionPending): P.QuestionPart[] {
  return [pd, ...(pd.more ?? [])];
}
/** A card that is not the plain single question: several at once, or any that apply. */
export function isCard(pd: P.QuestionPending) {
  return !!pd.multi || !!pd.more?.length;
}
/** The card's state, read only: a fresh one until something is picked or typed (never written while drawing). */
export function cardOf(pd: P.QuestionPending): QCard {
  const c = cards.get(pd.id);
  if (c) return c;
  const n = partsOf(pd).length;
  return { page: 0, picks: Array.from({ length: n }, () => []), words: Array.from({ length: n }, () => '') };
}
function put(pd: P.QuestionPending, c: QCard) {
  cards.set(pd.id, { ...c, page: c.page, picks: c.picks.map((p) => [...p]), words: [...c.words] });
}
// Only the visible part of the first pending item owns the composer.
export function composerQuestion(pending: P.Pending | undefined, answered: boolean) {
  if (answered || pending?.type !== 'question') return;
  const page = cardOf(pending).page;
  if (partsOf(pending)[page]?.allowText) return pending;
}

export function isAnswered(pd: P.QuestionPending, i: number) {
  const c = cardOf(pd);
  return (c.picks[i]?.length ?? 0) > 0 || !!c.words[i]?.trim() || !!c.files?.[i]?.length;
}
export function allAnswered(pd: P.QuestionPending) {
  return partsOf(pd).every((_, i) => isAnswered(pd, i));
}
export function setPage(pd: P.QuestionPending, page: number) {
  const c = cardOf(pd);
  put(pd, { ...c, page: Math.max(0, Math.min(page, partsOf(pd).length - 1)) });
}
/** A choice pressed: toggled where the question takes any that apply; chosen alone where it takes one (and words
 *  typed for it go, as an answer in words replaces the choice there). */
export function toggle(pd: P.QuestionPending, i: number, choiceId: string) {
  const c = cardOf(pd);
  const part = partsOf(pd)[i];
  const now = c.picks[i] ?? [];
  if (part.multi) c.picks[i] = now.includes(choiceId) ? now.filter((x) => x !== choiceId) : [...now, choiceId];
  else {
    c.picks[i] = [choiceId];
    c.words[i] = '';

  }
  put(pd, c);
}
export function setWords(pd: P.QuestionPending, i: number, text: string) {
  const c = cardOf(pd);
  const part = partsOf(pd)[i];
  c.words[i] = text;
  // On a question that takes one, words replace the choice.
  if (!part.multi && text.trim()) c.picks[i] = [];
  put(pd, c);
}
/** 1 to 9 on a card: the choice on the page in view. Round 14 (25): on a question that takes one, the choice is the
 *  answer, so it goes on at once (the next question, or every answer sent on the last), as a press of its key does. */
export function pickKey(pd: P.QuestionPending, n: number, app?: App, id?: string) {
  const c = cardOf(pd);
  const part = partsOf(pd)[c.page];
  const ch = part?.choices[n];
  if (!ch) return;
  if (app && id && !part.multi) return void choose(app, id, pd, c.page, ch.id);
  toggle(pd, c.page, ch.id);
}
/** A choice pressed on a question that takes one: chosen, then on to the next question or, on the last, sent. */
export async function choose(app: App, id: string, pd: P.QuestionPending, i: number, choiceId: string, via?: AnswerVia) {
  toggle(pd, i, choiceId);
  return advance(app, id, pd, via);
}

function titleOf(part: P.QuestionPart, ids: string[]) {
  return ids.map((id) => part.choices.find((c) => c.id === id)?.title ?? '').filter(Boolean);
}
/** The answer in the person's words, as the conversation will have it. */
export function answerWords(pd: P.QuestionPending) {
  const c = cardOf(pd);
  const parts = partsOf(pd);
  const one = (i: number) => [...titleOf(parts[i], c.picks[i] ?? []), ...(c.words[i]?.trim() ? [c.words[i].trim()] : [])].join(', ');
  return parts.length === 1 ? one(0) : parts.map((p, i) => `${p.header ?? p.text}: ${one(i)}`).join('; ');
}

/** Next on a card, or Send answers on its last page. */
export async function advance(app: App, id: string, pd: P.QuestionPending, via?: AnswerVia) {
  const c = cardOf(pd);
  const n = partsOf(pd).length;
  if (!isAnswered(pd, c.page)) {
    app.warn(WK.pickEach);
    return false;
  }
  if (c.page < n - 1) {
    setPage(pd, c.page + 1);
    return true;
  }
  return submit(app, id, pd, via);
}
/** Every answer of the card as `pending.answer` takes them: one for each question, in order. */
export function answersOf(pd: P.QuestionPending): P.QuestionAnswer[] {
  const c = cardOf(pd);
  return partsOf(pd).map((_, i) => ({
    ...(c.picks[i]?.length ? { choiceIds: c.picks[i] } : {}),
    ...(c.words[i]?.trim() ? { text: c.words[i].trim() } : c.files?.[i]?.length && !c.picks[i].length ? {text:'See attached files.'}:{}),
  }));
}
export function removeQuestionFile(pd:P.QuestionPending,i:number,id:string){
  const c=cardOf(pd);
  if(!c.files || c.uploading)return;
  c.files[i]=c.files[i].filter(f=>f!==id);
  put(pd,c);
}
export async function addQuestionFiles(app:App,pd:P.QuestionPending,i:number,items:(File|string)[]){
  const c=cardOf(pd);
  if(!items.length||c.uploading||!partsOf(pd)[i]?.allowText||!app.has('question-files')||app.guest)return;
  if(items.length+(c.files?.flat().length??0)>10){app.warn('Choose up to 10 files per answer.');return}
  c.uploading=true;
  put(pd,c);
  try {
    const {questionFile}=await import('../../state/work.svelte');
    for(const item of items){
      const f=await questionFile(app,item);
      const next=cards.get(pd.id);
      if(!next)break;
      next.files??=partsOf(pd).map(()=>[]);
      next.files[i].push(f.id);
      (next.labels??={})[f.id]=f.name;
      put(pd,next);
    }
  }catch(e){app.fail(e)}
  finally{
    const next=cards.get(pd.id);
    if(next){next.uploading=false;put(pd,next)}
  }
}
export async function answerWithFiles(app:App, id:string, pd:P.QuestionPending, words:string, files:string[]) {
  const page = cardOf(pd).page;
  if (cardOf(pd).uploading) {app.warn('Wait for your files to finish uploading.');return false}
  if (!partsOf(pd)[page].allowText || !app.has('question-files') || app.status !== 'open') {
    app.warn('This answer needs a connected computer that accepts files.');
    return false;
  }
  setWords(pd,page,words);
  const c = cardOf(pd);
  c.files ??= partsOf(pd).map(() => []);
  const merged=[...new Set([...c.files[page],...files])];
  if(merged.length+c.files.flat().length-c.files[page].length>10){app.warn('Choose up to 10 files per answer.');return false}
  c.files[page] = merged;
  put(pd,c);
  if (page < partsOf(pd).length - 1) {
    setPage(pd,page+1);
    return true;
  }
  return submit(app,id,pd);
}

/** Sends every answer of the card at once. */
export async function submit(app: App, id: string, pd: P.QuestionPending, via?: AnswerVia) {
  const s = app.shells.get(id);
  if (!s && !via) return false;
  if(cardOf(pd).uploading){app.warn('Wait for your files to finish uploading.');return false}
  const first = partsOf(pd).findIndex((_, i) => !isAnswered(pd, i));
  if (first >= 0) {
    setPage(pd, first);
    app.warn(WK.pickEach);
    return false;
  }
  const answers = answersOf(pd);
  if (via) {
    const ok = await via.answer(pd, { answers }, answerWords(pd));
    if (ok) cards.delete(pd.id);
    return ok;
  }
  if (!s) return false;
  app.held = id;
  try {
    const files = cardOf(pd).files;
    const attachments = files?.flat();
    await app.engine.pendingAnswer(attachments?.length && files
      ? {id:pd.id,fileAnswers:answers,attachments,fileCounts:files.map(f=>f.length)}
      : { id: pd.id, answers });
  } catch (e) {
    // r16-answer: the question had gone as she answered it: her answer goes to the agent as her message.
    if (cardOf(pd).files?.flat().length) { app.held=null; app.fail(e); return false; }
    const g = await import('../../state/answer-gone');
    const said = g.gone(e) ? await g.asMessage(app, id, answerWords(pd)) : (app.fail(e), null);
    if (!said) {
      app.held = null;
      return false;
    }
    app.answers.set(id, { kind: 'question', pending: pd, text: said, next: true });
    cards.delete(pd.id);
    return true;
  }
  const agent = app.agentName(s.agentId);
  app.answers.set(id, { kind: 'question', pending: pd, text: `${WK.answeredAll} ${agent} carries on.`, next: true });
  cards.delete(pd.id);
  told(app, WK.answeredAll, id);
  return true;
}
/** Skip: the agent goes on with its own judgment. */
export async function skip(app: App, id: string, pd: P.QuestionPending, via?: AnswerVia) {
  if (via) {
    if (await via.answer(pd, { skip: true }, '')) cards.delete(pd.id);
    return;
  }
  const s = app.shells.get(id);
  if (!s) return;
  app.held = id;
  try {
    await app.engine.pendingAnswer({ id: pd.id, skip: true });
  } catch (e) {
    app.held = null;
    return app.fail(e);
  }
  const agent = app.agentName(s.agentId);
  app.answers.set(id, { kind: 'question', pending: pd, text: WK.skipped(agent), next: true, quiet: true });
  cards.delete(pd.id);
  told(app, WK.skipped(agent), id);
}

/** A plan approved: the thread moves to Auto-edit to build (as the current Lumen's Approve & Build), or to Full
 *  access. A thread already past Auto-edit keeps its level. */
export function buildLevel(s: P.ThreadShell): P.Access | undefined {
  return s.access === 'plan' ? 'acceptEdits' : undefined;
}
export async function approvePlan(app: App, id: string, pd: P.RequestPending, full = false) {
  const s = app.shells.get(id);
  if (!s) return;
  const access = full ? 'fullAccess' : buildLevel(s);
  app.held = id;
  try {
    await app.engine.pendingAnswer({ id: pd.id, decision: 'allow', scope: 'once', ...(access ? { access } : {}) });
  } catch (e) {
    app.held = null;
    return app.fail(e);
  }
  const words = WK.approved(access ? accessName(access) : undefined);
  app.answers.set(id, { kind: 'request', pending: pd, text: WK.approvedBy(app.agentName(s.agentId), access ? accessName(access) : undefined), next: true });
  told(app, words, id);
}
/** A secret given, or not (null). The value goes straight to the engine and is not kept here. */
export async function answerSecret(app: App, id: string, pd: P.SecretPending, value: string | null) {
  const s = app.shells.get(id);
  if (!s) return false;
  app.held = id;
  try {
    await app.engine.pendingAnswer({ id: pd.id, ...(value ? { secret: value } : {}) });
  } catch (e) {
    app.held = null;
    app.fail(e);
    return false;
  }
  const agent = app.agentName(s.agentId);
  const text = !value ? WK.notShared(agent) : pd.delivery === 'env-file' ? `${WK.savedTo(pd.file ?? '.env')} ${agent} carries on.` : WK.shared(agent);
  app.answers.set(id, { kind: 'question', pending: pd, text, next: true, quiet: !value });
  told(app, value ? text : WK.notShared(agent), id);
  return true;
}

