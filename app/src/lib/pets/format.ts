// Round 24, lane pets: a pet of her own, as kept on her devices and by the engine (`lumen-pet/1`), and the strict
// check every one passes before it is kept or drawn: one an agent drew (a 12 x 10 grid for each of the six moods and
// a palette of three colours), or one she imported from a picture or a sprite sheet (a small PNG made here, rows as
// moods). Nothing in a pet is ever run or put into the page as markup: a grid is letters, a palette is three
// `#rrggbb`, a sheet is a PNG data URL drawn as a background image.
//
// The engine's mirror is crates/lumen-proto/src/pets.rs `check_pet`; the two hold the same limits.
import { CELLS, COLS, MOODS, ROWS, type Mood, type Palette } from './sprites';

export const PET_FORMAT = 'lumen-pet/1';
/** The most a kept sheet may weigh, as its data URL (the importer makes it far smaller). */
export const SHEET_MAX = 600_000;
/** The most frames a mood's row of a sheet may hold. */
export const FRAMES_MAX = 8;

export interface PetSheet {
  /** `data:image/png;base64,…` */
  png: string;
  /** One frame's size in the PNG, in pixels. */
  frameW: number;
  frameH: number;
  /** How many frames each mood's row holds, in MOODS order (rows of the PNG). */
  frames: number[];
}
export interface PetFile {
  format: typeof PET_FORMAT;
  id: string;
  name: string;
  by: 'person' | 'agent';
  /** A drawn pet: its colours and a grid for each mood. */
  palette?: Palette;
  moods?: Record<Mood, string[]>;
  /** An imported one: its picture. */
  sheet?: PetSheet;
}
export interface PetKept {
  pet: PetFile;
  savedAt: number;
}

const HEX = /^#[0-9a-f]{6}$/;
const BUILT_IN_IDS = ['none', 'mochi', 'byte', 'pip', 'tuft'];
const ID = /^[a-z0-9-]{1,40}$/;
const PNG = /^data:image\/png;base64,[A-Za-z0-9+/]+={0,2}$/;
// A name: plain characters only, no markup or control characters.
const NAME_BAD = /[<>{}\\\u0000-\u001f\u007f]/;

/** Every reason a grid is refused (`at` names it in the reasons). */
export function checkGrid(g: unknown, at: string): string[] {
  if (!Array.isArray(g)) return [`${at}: must be a list of ${ROWS} rows`];
  if (g.length !== ROWS) return [`${at}: must have ${ROWS} rows, has ${g.length}`];
  const bad: string[] = [];
  g.forEach((r, y) => {
    if (typeof r !== 'string') return void bad.push(`${at} row ${y + 1}: must be text`);
    if (r.length !== COLS) bad.push(`${at} row ${y + 1}: must be ${COLS} cells, is ${r.length}`);
    const odd = [...new Set([...r].filter((c) => !CELLS.includes(c)))];
    if (odd.length) bad.push(`${at} row ${y + 1}: only the letters ${CELLS} may be used, not ${odd.map((c) => JSON.stringify(c)).join(' ')}`);
  });
  if (!bad.length && !g.some((r: string) => /[asc]/.test(r))) bad.push(`${at}: draws no body`);
  return bad;
}

export function checkPalette(p: unknown): string[] {
  if (!p || typeof p !== 'object') return ['palette: must give a, s and c'];
  const o = p as Record<string, unknown>;
  const bad = (['a', 's', 'c'] as const).filter((k) => typeof o[k] !== 'string' || !HEX.test((o[k] as string).toLowerCase())).map((k) => `palette.${k}: must be a colour written #rrggbb`);
  const extra = Object.keys(o).filter((k) => !['a', 's', 'c'].includes(k));
  if (extra.length) bad.push(`palette: only a, s and c, not ${extra.join(', ')}`);
  return bad;
}

/** Every reason a pet is refused; none when it may be kept and drawn. */
export function checkPet(v: unknown): string[] {
  if (!v || typeof v !== 'object' || Array.isArray(v)) return ['a pet must be an object'];
  const p = v as Record<string, unknown>;
  const bad: string[] = [];
  const known = ['format', 'id', 'name', 'by', 'palette', 'moods', 'sheet'];
  const extra = Object.keys(p).filter((k) => !known.includes(k));
  if (extra.length) bad.push(`unknown fields: ${extra.join(', ')}`);
  if (p.format !== PET_FORMAT) bad.push(`format: must be ${PET_FORMAT}`);
  if (typeof p.id !== 'string' || !ID.test(p.id)) bad.push('id: 1 to 40 of a-z 0-9 -');
  if (typeof p.name !== 'string' || !p.name.trim() || [...p.name].length > 40 || NAME_BAD.test(p.name)) bad.push('name: 1 to 40 plain characters');
  if (p.by !== 'person' && p.by !== 'agent') bad.push('by: person or agent');
  const drawn = p.moods !== undefined || p.palette !== undefined;
  if (drawn === (p.sheet !== undefined)) bad.push('a pet is either drawn (palette and moods) or a picture (sheet), one of the two');
  if (drawn) {
    bad.push(...checkPalette(p.palette));
    const m = p.moods as Record<string, unknown> | undefined;
    if (!m || typeof m !== 'object') bad.push(`moods: must give ${MOODS.join(', ')}`);
    else {
      for (const k of MOODS) bad.push(...checkGrid(m[k], `moods.${k}`));
      const odd = Object.keys(m).filter((k) => !(MOODS as readonly string[]).includes(k));
      if (odd.length) bad.push(`moods: only ${MOODS.join(', ')}, not ${odd.join(', ')}`);
    }
  }
  if (p.sheet !== undefined) bad.push(...checkSheet(p.sheet));
  if (typeof p.id === 'string' && BUILT_IN_IDS.includes(p.id)) bad.push(`id: ${p.id} is a built-in pet's`);
  return bad;
}

export function checkSheet(v: unknown): string[] {
  if (!v || typeof v !== 'object') return ['sheet: must be an object'];
  const s = v as Record<string, unknown>;
  const bad: string[] = [];
  if (typeof s.png !== 'string' || !PNG.test(s.png)) bad.push('sheet.png: must be a PNG as a data: URL');
  else if (s.png.length > SHEET_MAX) bad.push(`sheet.png: at most ${SHEET_MAX} characters`);
  for (const k of ['frameW', 'frameH'] as const) if (!Number.isInteger(s[k]) || (s[k] as number) < 8 || (s[k] as number) > 256) bad.push(`sheet.${k}: a whole number from 8 to 256`);
  if (!Array.isArray(s.frames) || s.frames.length !== MOODS.length || !s.frames.every((n) => Number.isInteger(n) && n >= 1 && n <= FRAMES_MAX)) bad.push(`sheet.frames: ${MOODS.length} counts from 1 to ${FRAMES_MAX}`);
  const extra = Object.keys(s).filter((k) => !['png', 'frameW', 'frameH', 'frames'].includes(k));
  if (extra.length) bad.push(`sheet: unknown fields ${extra.join(', ')}`);
  return bad;
}

/** An id for a new pet from its name, unique among `taken`. */
export function petId(name: string, taken: Iterable<string>): string {
  const base =
    name
      .toLowerCase()
      .normalize('NFKD')
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '')
      .slice(0, 30) || 'pet';
  const have = new Set(taken);
  if (!have.has(base) && !BUILT_IN_IDS.includes(base)) return base;
  for (let i = 2; ; i++) if (!have.has(`${base}-${i}`)) return `${base}-${i}`;
}

// ---------- what an agent drew ----------

/** The request an agent is given for "Draw me a pet" (the engine sends it; pets.rs keeps the same words). */
export const DRAW_ASK = 'Draw a small pixel pet for a message box.';

export type Drawn = { ok: true; pet: PetFile } | { ok: false; why: string[] };

/** The pet in an agent's answer: the first JSON object in it (in a code block or not), checked strictly. Its name, id
 *  and maker are Lumen's, never the answer's. */
export function readDrawn(answer: string, name: string, taken: Iterable<string> = []): Drawn {
  const text = answer.length > 20_000 ? '' : answer;
  const fenced = /```(?:json)?\s*([\s\S]*?)```/.exec(text)?.[1];
  const raw = fenced ?? text.slice(text.indexOf('{'), text.lastIndexOf('}') + 1);
  let v: unknown;
  try {
    v = JSON.parse(raw);
  } catch {
    return { ok: false, why: ['the answer held no pet as JSON'] };
  }
  if (!v || typeof v !== 'object' || Array.isArray(v)) return { ok: false, why: ['the answer held no pet as JSON'] };
  const o = v as Record<string, unknown>;
  const extra = Object.keys(o).filter((k) => k !== 'palette' && k !== 'moods');
  const pet: PetFile = { format: PET_FORMAT, id: petId(name, taken), name: name.trim().slice(0, 40) || 'My pet', by: 'agent', palette: o.palette as Palette, moods: o.moods as Record<Mood, string[]> };
  const why = [...(extra.length ? [`only palette and moods, not ${extra.join(', ')}`] : []), ...checkPet(pet)];
  return why.length ? { ok: false, why } : { ok: true, pet: { ...pet, palette: lower(pet.palette!) } };
}
const lower = (p: Palette): Palette => ({ a: p.a.toLowerCase(), s: p.s.toLowerCase(), c: p.c.toLowerCase() });
