import type { Entry, ThreadShell } from '../protocol/types';
import type { BoatSandbox } from '../protocol/types-boat';

export function linked(s: BoatSandbox, shells: ReadonlyMap<string, ThreadShell>) {
  const threads = (s.threads ?? []).map(id => shells.get(id)).filter((t): t is ThreadShell => !!t);
  return threads.find(active) ?? threads[0];
}

export const active = (t?: ThreadShell) => t?.run === 'working' || t?.run === 'waiting';

export function currentStep(entries: Entry[], mapped: Record<string, string> | undefined, s: BoatSandbox) {
  if (!mapped) return;
  const e = entries.findLast(e => e.type === 'agent' && e.state === 'working');
  if (e?.type !== 'agent') return;
  return e.steps.findLast(step => step.kind === 'run' && step.state === 'running' &&
    (mapped[step.id] === s.id || mapped[step.id] === s.name));
}

// Only remove a simple boat exec prefix. Preserve compound commands and unusual wrappers.
export function displayCommand(cmd: string) {
  return cmd.replace(/^\s*boat\s+exec\s+[\w.-]+\s+--\s+/, '').trim();
}

// Ignore ambiguous ratios (dates, URLs, fractions without a unit) and impossible values.
export function progress(line?: string) {
  if (!line) return;
  const text = line.slice(-512).trim();
  const counts = /(?:^|\s)(\d{1,3}(?:,\d{3})+|\d+)\s*(?:of|\/)\s*(\d{1,3}(?:,\d{3})+|\d+)\s+(rows?|files?|tests?|items?|steps?|tasks?|packages?|records?|objects?|chunks?|bytes?)\b/i.exec(text);
  if (counts) {
    const [done, total] = counts.slice(1, 3).map(n => Number(n.replaceAll(',', '')));
    if (Number.isSafeInteger(total) && total > 0 && done <= total) {
      return { label: counts[1] + ' / ' + counts[2] + ' ' + counts[3], percent: 100 * done / total };
    }
  }
  const pct = /(?:^|[\s(:[])(\d{1,3}(?:\.\d+)?)%(?=$|[\s)\],.])/.exec(text);
  if (pct && Number(pct[1]) <= 100) return { label: pct[1] + '%', percent: Number(pct[1]) };
}
