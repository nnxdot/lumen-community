// An amount of dollars as a person types it: "50", "$50", "1,250.50", "12,5" (a decimal comma), " 40 ". Empty takes
// the budget off. Pure, so the rules are tested apart from any page.
export type Parsed = { kind: 'empty' } | { kind: 'bad' } | { kind: 'big' } | { kind: 'ok'; usd: number };

export const DOLLARS_MOST = 1_000_000;

export function parseDollars(raw: string): Parsed {
  let s = raw.trim().replace(/^\$\s*/, '').replace(/\s*(usd|dollars?)$/i, '').replace(/\s/g, '');
  if (!s) return { kind: 'empty' };
  // One comma with one or two digits after it and no point: a decimal comma ("12,5"). Otherwise commas group thousands.
  if (/^\d+,\d{1,2}$/.test(s)) s = s.replace(',', '.');
  else if (/^\d{1,3}(,\d{3})+(\.\d+)?$/.test(s)) s = s.replace(/,/g, '');
  if (!/^\d+(\.\d+)?$/.test(s) && !/^\.\d+$/.test(s)) return { kind: 'bad' };
  const usd = Math.round(Number(s) * 100) / 100;
  if (!Number.isFinite(usd)) return { kind: 'bad' };
  if (usd > DOLLARS_MOST) return { kind: 'big' };
  return usd === 0 ? { kind: 'empty' } : { kind: 'ok', usd };
}

// r11-more: a number of tokens as a person types it for a budget in tokens: "5000000", "5,000,000", "5M", "500k",
// "1.5m", "2B", "40 tokens". Empty takes the budget off.
export type ParsedTokens = { kind: 'empty' } | { kind: 'bad' } | { kind: 'big' } | { kind: 'ok'; tokens: number };
export const TOKENS_MOST = 1_000_000_000_000;

export function parseTokens(raw: string): ParsedTokens {
  let s = raw.trim().replace(/\s*tokens?$/i, '').replace(/\s/g, '');
  if (!s) return { kind: 'empty' };
  const m = /^([\d.,]+)([kmb])?$/i.exec(s);
  if (!m) return { kind: 'bad' };
  s = m[1];
  if (/^\d{1,3}(,\d{3})+$/.test(s)) s = s.replace(/,/g, '');
  if (!/^\d+(\.\d+)?$/.test(s)) return { kind: 'bad' };
  const times = { k: 1e3, m: 1e6, b: 1e9 }[(m[2] ?? '').toLowerCase() as 'k' | 'm' | 'b'] ?? 1;
  const tokens = Math.round(Number(s) * times);
  if (!Number.isFinite(tokens)) return { kind: 'bad' };
  if (tokens > TOKENS_MOST) return { kind: 'big' };
  return tokens === 0 ? { kind: 'empty' } : { kind: 'ok', tokens };
}
