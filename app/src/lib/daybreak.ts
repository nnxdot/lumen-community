import type { Agent, Model } from './protocol/types';

// The engine carries program and model together through every existing model choice.
export type Program = 'Blue' | 'Red';
export function program(id?: string): Program | undefined {
  if (id?.startsWith('daybreakBlue:')) return 'Blue';
  if (id?.startsWith('daybreakRed:')) return 'Red';
}
export const baseModel = (id: string) => id.replace(/^daybreak(Blue|Red):/, '');
export const plainName = (name: string) => name.replace(/ · Daybreak (Blue|Red)$/, '');
export function programs(a?: Agent): Program[] {
  if (!a || a.id.split('~')[0] !== 'codex' || a.problem) return [];
  return (['Blue', 'Red'] as const).filter(p => a.models.some(m => program(m.id) === p));
}
export function choices(a?: Agent, mode?: Program): Model[] {
  if (!a || a.id.split('~')[0] !== 'codex') return a?.models ?? [];
  if (mode && !programs(a).includes(mode)) return [];
  return a.models.filter(m => program(m.id) === mode && !/^gpt-daybreak-(blue|red)-latest$/.test(m.id));
}
export function switchModel(a: Agent, id: string | undefined, mode?: Program): string | undefined {
  const available = choices(a, mode);
  const base = baseModel(id || a.defaultModel || '');
  return (available.find(m => baseModel(m.id) === base) ??
    available.find(m => baseModel(m.id) === a.defaultModel) ?? available[0])?.id;
}
