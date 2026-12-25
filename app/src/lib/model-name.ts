// r12-settings ("it should just show the model name"): a model's name as every place shows it. The one its agent
// gives (OpenCode's catalogue has them, read by the engine), and only where there is none its id tidied
// ("claude-haiku-5-5" is "Claude Haiku 5.5"). Never its provider. Small and with no imports, so the app's own
// `modelName` uses it without carrying the menu's grouping (models-r12.ts) in the first script.
import { baseModel, program } from './daybreak';
import type { Model } from './protocol/types';

/** Words an id spells in lower case, as their makers write them. */
const CASE: Record<string, string> = {
  gpt: 'GPT', glm: 'GLM', deepseek: 'DeepSeek', minimax: 'MiniMax', qwq: 'QwQ', xai: 'xAI', ai: 'AI', oss: 'OSS',
  mini: 'mini', nano: 'nano', it: 'IT', vl: 'VL', r1: 'R1', k2: 'K2', m1: 'M1',
};

function word(t: string): string {
  const k = t.toLowerCase();
  if (CASE[k]) return CASE[k];
  if (/^o\d+$/.test(k)) return k;
  if (/^v\d/.test(k)) return 'V' + k.slice(1);
  return k.charAt(0).toUpperCase() + k.slice(1);
}

/** Whether an id ends in "free" (OpenCode's free ones: `hy4-flash-free`, `x:free`). */
export const freeById = (id: string) => /(^|[-:_/])free$/i.test(id);

// Round 18 (lane picker, Sam's 02: a reply said "claude-opus-5-5 · High"): ids whose makers name them otherwise than
// their words read. Claude's own ids (no provider before them: Claude Code's) by family and version, as Claude Code
// names them ("Opus 5.5"), in either order of the id ("claude-opus-5-5", "claude-3-5-sonnet"); in a list of many
// makers (`anthropic/claude-opus-5-5`, OpenCode's) the maker's word stays ("Claude Opus 5.5"). GLM's number joins
// its name ("GLM-5.4").
const CLAUDE = /^(?:claude[-_])?(?:(opus|sonnet|haiku|fable)(?:[-_](\d{1,2})(?:[-_.](\d{1,2}))?)?|(\d{1,2})(?:[-_.](\d{1,2}))?[-_](opus|sonnet|haiku|fable))(?:[-_](?:\d{8}|latest))?(?:\[1m\])?$/i;

function known(bare: string): string | null {
  const c = CLAUDE.exec(bare);
  if (c) {
    const family = (c[1] ?? c[6]).toLowerCase();
    const v = c[1] ? [c[2], c[3]] : [c[4], c[5]];
    const name = family.charAt(0).toUpperCase() + family.slice(1);
    return v[0] ? `${name} ${v.filter(Boolean).join('.')}` : name;
  }
  return null;
}

/** An id as a name: its provider's prefix, a date and a trailing "free" left off; numbers side by side as a version. */
export function tidyId(id: string): string {
  const mode = program(id);
  if (mode) return tidyId(baseModel(id)) + ' · Daybreak ' + mode;
  const last = id.split('/').pop() ?? id;
  const bare = last.replace(/[:_-]free$/i, '').replace(/:.*$/, '');
  const k = last === id ? known(bare) : null;
  if (k) return k;
  const toks = bare.split(/[-_\s]+/).filter((t) => t && !/^\d{8}$/.test(t) && !/^\d{4}-\d{2}-\d{2}$/.test(t));
  const out: string[] = [];
  for (const t of toks) {
    const prev = out[out.length - 1];
    // "5", "5" is 5.5; "gpt", "6" is GPT-6; "GPT-5", "6" is GPT-5.6.
    if (prev && /^\d{1,2}$/.test(t) && /(^|-)\d{1,2}$/.test(prev) && !/\./.test(prev)) out[out.length - 1] = `${prev}.${t}`;
    else if ((prev === 'GPT' || prev === 'GLM') && /^\d/.test(t)) out[out.length - 1] = `${prev}-${t}`;
    else if (/^\d+[bmk]$/i.test(t)) out.push(t.toUpperCase());
    else out.push(/^\d/.test(t) ? t : word(t));
  }
  return out.join(' ') || id;
}

/** Whether a name is only its id (the agent gave none). */
function bareName(m: Model): boolean {
  const n = m.name.trim();
  if (!n || n === m.id) return true;
  const last = m.id.split('/').pop() ?? m.id;
  return n === last || (!/\s/.test(n) && /[-_/]/.test(n) && n === n.toLowerCase());
}

/** A model's name as a menu shows it: its own, else its id tidied. Never its provider. */
export function modelName(m: Model): string {
  return bareName(m) ? tidyId(m.id) : m.name.trim();
}

/** Round 18 (lane picker): a model named for people wherever one is named (a reply's line, the message box's key, a
 *  thread's header, a switch line, usage and spending): the agent's own entry for it where its list has one, else
 *  the id as a name ("claude-opus-5-5" is "Opus 5.5", "gpt-5-6-sol" is "GPT-5.6 Sol"). */
export function nameModel(id: string, models?: readonly Model[]): string {
  const m = models?.find((x) => x.id === id);
  return m ? modelName(m) : tidyId(id);
}

/** A model and its effort as people read them: "Opus 5.5 High", no dot between; either alone where the other is
 *  missing. */
export function modelWords(model: string | undefined, effort: string | undefined): string {
  return [model, effort ? effort.charAt(0).toUpperCase() + effort.slice(1) : ''].filter(Boolean).join(' ');
}
