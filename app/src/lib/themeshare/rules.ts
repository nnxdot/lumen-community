// Round 18 (lane themeshare): the rules a theme's sharing fields are held to (lumen-proto themeshare.rs check_share),
// apart from share.ts so the theme check (format.ts) takes no list of fonts with it.
export type CreditFor = 'font' | 'icons' | 'picture' | 'marks';
export interface ThemeCredit { for: CreditFor; name: string; author: string; licence: string; link: string }
export interface ThemeShareFields { author?: string; description?: string; version?: string; licence?: string; credits?: ThemeCredit[] }

export const L = { author: 60, description: 280, version: 20, licence: 40, credits: 40, credit: 80, link: 300 };
const len = (s: string) => [...s].length;
const plain = (s: string, most: number) => len(s) <= most && !/\p{Cc}/u.test(s);
const linkOk = (l: string) => l === '' || (l.startsWith('https://') && l.length <= L.link && !/[\s\p{Cc}<>"'\\]/u.test(l));
const licenceOk = (l: string) => len(l) <= L.licence && /^[A-Za-z0-9.+\-() ]*$/.test(l);
const str = (v: unknown) => (typeof v === 'string' ? v : '');

/** Every problem with a theme's sharing fields, in words (themeshare.rs check_share). */
export function shareProblems(t: ThemeShareFields): string[] {
  const out: string[] = [];
  if (!plain(str(t.author), L.author)) out.push(`author must be at most ${L.author} characters of plain text (a display name).`);
  if (!plain(str(t.description), L.description)) out.push(`description must be at most ${L.description} characters of plain text.`);
  const v = str(t.version);
  if (len(v) > L.version || !/^[A-Za-z0-9.+-]*$/.test(v)) out.push(`version must be at most ${L.version} letters, digits, dots, dashes and pluses ("1.0").`);
  if (!licenceOk(str(t.licence))) out.push(`licence must be at most ${L.licence} characters: an SPDX name such as CC-BY-4.0, MIT or CC0-1.0.`);
  const cs = Array.isArray(t.credits) ? t.credits : [];
  if (cs.length > L.credits) out.push(`credits has ${cs.length} entries; at most ${L.credits}.`);
  cs.slice(0, L.credits).forEach((c, i) => {
    if (!['font', 'icons', 'picture', 'marks'].includes(c?.for)) out.push(`credits[${i}].for must be font, icons, picture or marks.`);
    if (!str(c?.name).trim() || !plain(str(c?.name), L.credit)) out.push(`credits[${i}].name must be 1 to ${L.credit} characters of plain text.`);
    if (!plain(str(c?.author), L.credit)) out.push(`credits[${i}].author must be at most ${L.credit} characters of plain text.`);
    if (!licenceOk(str(c?.licence))) out.push(`credits[${i}].licence must be at most ${L.licence} characters: an SPDX name such as OFL-1.1.`);
    if (!linkOk(str(c?.link))) out.push(`credits[${i}].link must be empty or an https:// address of at most ${L.link} characters.`);
  });
  return out;
}

