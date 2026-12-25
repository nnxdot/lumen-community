import type { Entry } from '../../protocol/types';
import { followUp } from './writing-aids';

// Only use the open conversation. Build the index when the reply changes, not per key.
// Learn phrasing and vocabulary without storing prompts or replaying whole messages.
export function predictions(entries: readonly Entry[], native?: { entryId: string; text: string }) {
  const last = entries.at(-1);
  if (last?.type !== 'agent' || last.state !== 'done') return;
  const reply = prose(last.text);
  const next = native?.entryId === last.id ? native.text.trim() : '';
  const predicted = next && next.length <= 160 && !/[\r\n]/.test(next) && /^[\p{L}\p{N}]/u.test(next) ? next : '';
  if (!reply && !predicted) return;
  const recent = entries.slice(-17, -1).reverse();
  const prompts = recent.flatMap(e => e.type === 'user' && !e.attachments?.length && !e.mentions?.length
    && /^[\p{L}]/u.test(e.text) && e.text.length < 500 ? [e.text] : []);
  const lower = prompts.filter(s => /^[a-z]/.test(s)).length > prompts.length / 2;
  const informal = prompts.find(s => /\b(?:can|could) (?:you|u)\b/i.test(s))?.match(/\b(can|could) (you|u)\b/i)?.[0];
  const ask = informal?.toLowerCase() ?? 'can you';
  const phrase = (s: string) => (lower ? s[0].toLowerCase() : s[0].toUpperCase()) + s.slice(1);
  const questions: string[] = [];
  const add = (...lines: string[]) => questions.push(...lines.map(phrase));
  const file = reply.match(/`([\w.-]{1,48}\.[a-z]{1,8})`/i)?.[1];
  const platform = reply.match(/\b(?:Windows|Android|iOS|macOS|Linux|Mac|iPhone)\b/i)?.[0];
  const broken = /\b(?:failed|failure|error|blocked|exception|broken|crash(?:ed)?)\b/i.test(reply);
  if (broken) add('What went wrong?', 'Why did it fail?', 'Can you explain the failure?');
  if (/\b(?:slower|slowest|faster|timings?|took|bottleneck|benchmark\w*)\b/i.test(reply)) {
    const build = reply.match(/\bbuild (\d{1,6})\b/i)?.[1];
    const prior = [reply, ...recent.flatMap(e => e.type === 'notice' ? [] : [prose(e.text)])]
      .flatMap(s => [...s.matchAll(/\bbuild (\d{1,6})\b/gi)].map(m => m[1]))
      .find(n => !build || Number(n) < Number(build));
    add('What took the longest?', 'How much faster is it?', 'Can you compare it to ' + (prior ? 'Build ' + prior : 'the previous build') + '?');
    if (platform) add('Why is ' + platform + ' slower?', 'Can you make it faster on ' + platform + '?');
  }
  if (file) add('What changed in ' + file + '?', 'Can you show me the changes in ' + file + '?');
  if (/\b(?:options?|alternatives?|prefer|choose)\b/i.test(reply)) add('Which would you pick?', 'Can you compare the options?');
  if (/\b(?:fixed|implemented|updated|added|changed|tested|tests?|passed)\b/i.test(reply)) {
    add('How can I test it?', 'Can you show me what changed?', 'What did you test?');
    if (platform) add('Can you test it on ' + platform + '?');
  }
  if (/\b(?:layout|design|preview|mockup|interface|ui|look)\b/i.test(reply)) {
    add('How does it look on mobile?', 'Can you show me a preview?', 'What about dark mode?');
  }
  if (/\b(?:plan|steps|approach|proposal)\b/i.test(reply)) add('What are the risks?', 'Can you break it down?');
  const fallback = followUp(entries);
  if (fallback) add(fallback.text);
  const empty = questions.length > 1 || /\?\s*$/.test(reply) ? questions[0] : '';
  add('Can you explain that?', 'Can you show me an example?', 'What about mobile?', 'How does that work?', 'Why is that?');
  // Prefer familiar question openings, but keep the subject tied to this reply.
  const openings = prompts.map(s => s.toLowerCase().split(/\s+/).slice(0, 2).join(' '));
  const score = (s: string) => openings.filter(o => o.includes(' ') && s.toLowerCase().startsWith(o + ' ')).length;
  const lines = [...new Set([...questions.map(s => s.replace(/^can you/i, phrase(ask))), ...questions])].sort((a, b) => score(b) - score(a));

  // Longer free-form drafts can still finish an in-context word. Only ordinary
  // words, never a URL, code fragment, number, command or arbitrary reply text.
  const words = new Map<string, number>();
  for (const s of [reply, ...prompts.map(prose)]) {
    for (const word of s.split(/[\s,;!?()]+/)) {
      const w = word.replace(/\.$/, '');
      if (/^\p{Lu}?\p{Ll}{4,20}$/u.test(w)) words.set(w, (words.get(w) ?? 0) + 1);
    }
  }
  const vocabulary = [...words.keys()].sort((a, b) => words.get(b)! - words.get(a)!);
  const completePhrase = learnedPhrases(prompts);
  return {
    id: last.id,
    suffix(draft: string, useNative = true) {
      if (!draft) return (useNative && predicted) || empty;
      if (useNative && predicted && predicted.slice(0, draft.length).toLowerCase() === draft.toLowerCase()) {
        return predicted.slice(draft.length);
      }
      if (draft.length < 2 || draft.length > 256 || !/^[\p{L}][\p{L}\p{N} ,.'’?!-]*$/u.test(draft)) return '';
      const start = draft.toLowerCase();
      const learned = completePhrase(start);
      if (learned) return learned;
      const line = lines.find(s => s.toLowerCase().startsWith(start));
      if (line) return line.slice(draft.length);
      const part = start.match(/(?:^| )(\p{L}{3,})$/u)?.[1];
      if (!part) return '';
      const word = vocabulary.find(w => w.toLowerCase().startsWith(part));
      return word?.slice(part.length) ?? '';
    },
  };
}

function prose(text: string) {
  return text.slice(-2400).replace(/(?:```|~~~)[\s\S]*?(?:```|~~~|$)/g, ' ')
    .replace(/^\s*(?:>|\$|::browser-complete|https?:\/\/).*$/gm, '').trim();
}

// Predict a few words from repeated phrasing, even mid-sentence. Require the
// same sequence in two separate human messages. Ignore pasted code and links.
function learnedPhrases(prompts: string[]) {
  const counts = new Map<string, number>();
  for (const prompt of prompts) {
    if (!/^[\p{L} ,.'’?!-]+$/u.test(prompt)) continue;
    const seen = new Set<string>();
    for (const clause of prompt.toLowerCase().split(/[.,?!]/)) {
      const tokens = clause.trim().split(/ +/);
      for (let i = 0; i + 2 < tokens.length; i++) {
        for (let n = 3; n <= 5 && i + n <= tokens.length; n++) {
          const seq = tokens.slice(i, i + n);
          if (seq.every(w => /^[\p{Ll}'’]{1,16}$/u.test(w))) seen.add(seq.join(' '));
        }
      }
    }
    for (const key of seen) counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const common = [...counts.keys()].filter(s => counts.get(s)! > 1)
    .sort((a, b) => counts.get(b)! - counts.get(a)! || b.length - a.length);
  return (draft: string) => {
    const tokens = draft.split(' ');
    for (let n = Math.min(5, tokens.length); n >= 3; n--) {
      const prefix = tokens.slice(-n).join(' ');
      const phrase = common.find(s => s.startsWith(prefix) && s !== prefix);
      if (phrase) return phrase.slice(prefix.length);
    }
    return '';
  };
}
