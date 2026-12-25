// A tiny English language model. Fit once on first opt-in use, exclusively
// from these authored examples. Never add dictation or dictionary entries.
// Rank alternatives within a verb family to preserve tense and meaning.
const examples = [
  'I am ready. I am here. I have time. I do agree. I was there.',
  'You are ready. You are here. You have time. You do agree. You were there.',
  'We are ready. We are here. We have time. We do agree. We were there.',
  'They are ready. They are here. They have time. They do agree. They were there.',
  'He is ready. He is here. He has time. He does agree. He was there.',
  'She is ready. She is here. She has time. She does agree. She was there.',
  'It is ready. It is here. It has time. It does work. It was there.',
  'We have finished. They have left. You have mail. I have arrived.',
  'She has finished. He has left. It has changed. They do work. We do care.',
  'I do care. You do matter. He does work. She does care. It does matter.',
  'They were late. We were early. You were ready. He was late. She was early. It was fine. I was ready.',
  'These are new. These are open. These have changed. These have arrived.',
  'Those are new. Those are open. Those have changed. Those have arrived.',
  'This is new. This is open. This has changed. This has arrived.',
  'Files are ready. Files are open. Files have moved. Files have changed.',
  'Tests are running. Tests are ready. Tests have finished. Tests have passed.',
  'Changes are ready. Changes are here. Changes have arrived. Changes have landed.',
];

const families = [['am', 'is', 'are'], ['have', 'has'], ['do', 'does'], ['was', 'were']];
function train() {
  const counts = new Map<string, number>();
  for (const sentence of examples.join(' ').toLowerCase().split('.')) {
    const tokens = sentence.match(/[a-z]+/g) ?? [];
    for (let i = 1; i < tokens.length; i++) {
      const pair = tokens[i - 1] + ' ' + tokens[i];
      counts.set(pair, (counts.get(pair) ?? 0) + 1);
    }
  }
  // Additive smoothing. Abstain on unseen subjects, weak evidence and ties.
  return (subject: string, verb: string) => {
    const family = families.find(group => group.includes(verb));
    if (!family) return verb;
    const scores = family.map(v => (counts.get(subject + ' ' + v) ?? 0) + 0.25);
    const best = Math.max(...scores);
    return best / scores.reduce((a, b) => a + b) >= 0.8 ? family[scores.indexOf(best)] : verb;
  };
}
let predict: ReturnType<typeof train> | undefined;

// Keep identifiers, links, quotations and code out of the candidate spans.
// Include unfinished quotations because live previews often cut them short.
const protectedText = /(```[\s\S]*?(?:```|$)|`[^`]*(?:`|$)|"[^"]*(?:"|$)|“[^”]*(?:”|$)|‘[^’]*(?:’|$)|\B'[^'\n]+'|\b\d+(?:\.\d+)? +um\b|\b[Uu]h +huh\b|(?:^|\s)\S*(?:[/@_]|\w[.:-]\w)\S*)/g;
export function cleanup(text: string, lang: string, fillers = false, grammar = false) {
  if (!/^en(?:[-_]|$)/i.test(lang) || (!fillers && !grammar)) return text;
  return text.split(protectedText).map((span, i) => {
    if (i % 2) return span;
    if (fillers) span = span.replace(/(^|\s)(?:(?:[Uu]+h+|[Uu]+m+|[Ee]rm+)[,.!?]*(?=\s|$)[ \t]*)+/g, '$1');
    if (!grammar) return span;
    const rank = predict ??= train();
    return span.replace(/\b([a-z]+)((?: +(?:really|already|still|usually|often|also|always|just))? +)(am|is|are|have|has|does|do|was|were)\b/gi,
      (whole, subject: string, gap: string, verb: string, at: number) => {
        // Preserve subjunctives ("if I were …"), acronyms and contractions.
        if (verb !== verb.toLowerCase() || /^were$/.test(verb) || /['’]/.test(span[at + whole.length] ?? '')) return whole;
        return subject + gap + rank(subject.toLowerCase(), verb);
      }).replace(/\bi\b/g, 'I').replace(/(^|[.!?]\s+)([a-z])(?=[a-z]*\b)/g, (_, start, c) => start + c.toUpperCase());
  }).join('').trim();
}
