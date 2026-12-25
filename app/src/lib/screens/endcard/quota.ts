// Round 28 (item 118): an agent's own words on its usage limit, as the engine kept them (the reply's failure message),
// for the end card's limit row: as the agent sent them, with its links kept as links. Only a JSON wrapper round them
// is taken off (OpenRouter through Pi: `402: {"message":"This request requires more credits…","code":402}`).
import type { AgentEntry } from '../../protocol/types';

/** The words to show, or '' where the reply kept none. */
export function quotaWords(e: AgentEntry | undefined): string {
  const m = (e?.failure?.message ?? '').trim();
  const j = /^(?:\d{3}\s*:\s*)?(\{[\s\S]*\})$/.exec(m);
  if (j) {
    try {
      const v = JSON.parse(j[1]) as { message?: unknown; error?: { message?: unknown } | string };
      const inner = typeof v.message === 'string' ? v.message : typeof v.error === 'string' ? v.error : typeof v.error?.message === 'string' ? v.error.message : '';
      if (inner.trim()) return inner.trim();
    } catch {
      /* not JSON after all: the words as they are */
    }
  }
  return m;
}

export type Part = { text: string; url?: string };

/** The words cut into plain text and web links (http and https only), a sentence's last stop left out of a link. */
export function linkParts(text: string): Part[] {
  const out: Part[] = [];
  const re = /https?:\/\/[^\s<>"']+/g;
  let at = 0;
  for (let m = re.exec(text); m; m = re.exec(text)) {
    let url = m[0];
    while (/[.,;:!?)\]]$/.test(url)) url = url.slice(0, -1);
    if (m.index > at) out.push({ text: text.slice(at, m.index) });
    out.push({ text: url, url });
    at = m.index + url.length;
    re.lastIndex = at;
  }
  if (at < text.length) out.push({ text: text.slice(at) });
  return out;
}
