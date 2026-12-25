// r13-agents: what Settings' editor of an agent's own environment values works with (EnvRows.svelte): its rows, the
// values they send, and the names that look like a secret's (marked secret by themselves; she can change it). As the
// engine checks them (crates/lumen-engine/src/agent_env.rs).
import type { AgentEnvValue } from '../../protocol/types';

export type EnvRow = { key: string; value: string; secret: boolean; kept: boolean; touched: boolean };

const SECRET_WORDS = ['KEY', 'TOKEN', 'SECRET', 'PASSWORD', 'PASSWD', 'CREDENTIAL', 'AUTH', 'PRIVATE', 'SESSION', 'COOKIE'];
/** A name that looks like a secret's. */
export const looksSecret = (key: string) => SECRET_WORDS.some((w) => key.toUpperCase().includes(w));
/** A value that looks like a key: long, one word, no spaces (`sk-…`). */
export const valueLooksSecret = (v: string) => /^(sk-|sk_|ghp_|gho_|xox|AIza|cog_|pk_|rk_)/.test(v) || (v.length >= 24 && /^[A-Za-z0-9_\-.:+/=]+$/.test(v) && /\d/.test(v) && /[A-Za-z]/.test(v));
/** An environment variable's name, and not one of Lumen's own. */
export const goodKey = (k: string) => /^[A-Za-z_][A-Za-z0-9_]{0,119}$/.test(k) && !k.toUpperCase().startsWith('LUMEN_');

export const rowsOf = (vs: AgentEnvValue[] | undefined): EnvRow[] =>
  (vs ?? []).map((v) => ({ key: v.key, value: v.value ?? '', secret: !!v.secret, kept: !!(v.secret && v.set), touched: true }));
export const blankRow = (): EnvRow => ({ key: '', value: '', secret: false, kept: false, touched: false });

/** What the rows send: empty rows left out; a kept secret not typed again keeps the one kept. */
export const valuesOf = (rows: EnvRow[]): AgentEnvValue[] =>
  rows
    .filter((r) => r.key.trim())
    .map((r) => (r.secret ? { key: r.key.trim(), secret: true, ...(r.value ? { value: r.value } : {}) } : { key: r.key.trim(), value: r.value }));

/** Why the rows can't be saved, or null. */
export function problemOf(rows: EnvRow[], words: { keyBad: string; twice: string; oauth?: (k: string) => string }): string | null {
  const keys = rows.map((r) => r.key.trim()).filter(Boolean);
  if (keys.some((k) => !goodKey(k))) return words.keyBad;
  // r17-terms: a sign-in's token is never kept (the engine refuses it too).
  const oauth = keys.find((k) => k.toUpperCase().includes('OAUTH'));
  if (oauth && words.oauth) return words.oauth(oauth);
  if (new Set(keys.map((k) => k.toUpperCase())).size !== keys.length) return words.twice;
  return null;
}

/** Each agent's API key variables, as the engine's `key_vars` names them (the hint under the rows). */
const PROVIDERS = ['ANTHROPIC_API_KEY', 'OPENAI_API_KEY', 'OPENROUTER_API_KEY', 'GEMINI_API_KEY'];
export const KEY_HINT: Record<string, string[]> = {
  claude: ['ANTHROPIC_API_KEY', 'ANTHROPIC_AUTH_TOKEN'],
  codex: ['OPENAI_API_KEY', 'CODEX_API_KEY'],
  cursor: ['CURSOR_API_KEY'],
  muse: ['META_API_KEY'],
  devin: ['WINDSURF_API_KEY'],
  opencode: PROVIDERS,
  pi: PROVIDERS,
};
