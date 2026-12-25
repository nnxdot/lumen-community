// Round 24, lane pets (item 18): the four built-in composer pets, exactly as Sam approved them in
// drawings/composer-pets.html ("i like the visualized ones keep those"): Mochi, Byte, Pip and Tuft, each a 12 x 10
// pixel grid with its palette, and the face stamped on for each mood (`face`, the drawing's own function).
//
// Their palettes are the art: the one place in the pets where a colour is written in (the theme guard lists this file
// with that reason). The rest of a pet's pixels follow the theme: `k` (eyes and mouth) is the theme's words colour,
// `w` (a light patch: Byte's screen, an eye's glint) the theme's ground, `d` (the shadow under it) the theme's shade.

/** The six moments a pet shows, each one the thread is already in (state.ts). */
export const MOODS = ['sleep', 'watch', 'work', 'ask', 'done', 'fail'] as const;
export type Mood = (typeof MOODS)[number];
/** The face each mood wears (the drawing's names). */
export type Face = 'sleep' | 'look' | 'focus' | 'open' | 'happy' | 'sad';
export const FACE_OF: Record<Mood, Face> = { sleep: 'sleep', watch: 'look', work: 'focus', ask: 'open', done: 'happy', fail: 'sad' };

export const COLS = 12;
export const ROWS = 10;
/** The letters a grid may hold: `.` nothing, `a` body, `s` shade, `c` cheek or antenna, `d` ground shadow, `k` dark
 *  (eyes, mouth), `w` light. */
export const CELLS = '.asdkwc';

export interface Palette {
  a: string;
  s: string;
  c: string;
}
export interface PixelPet {
  pal: Palette;
  body: string[];
  eyes: [number, number][];
  mouth: [number, number] | null;
  cheeks?: [number, number][];
  screen?: boolean;
}

export const BUILT_IN = ['mochi', 'byte', 'pip', 'tuft'] as const;
export type BuiltIn = (typeof BUILT_IN)[number];
export const isBuiltIn = (x: unknown): x is BuiltIn => typeof x === 'string' && (BUILT_IN as readonly string[]).includes(x);

// The drawing's PETS, unchanged.
export const PETS: Record<BuiltIn, PixelPet> = {
  mochi: {
    pal: { a: '#b79cf7', s: '#9a7ee8', c: '#f4a6c0' },
    body: ['............', '...aaaaaa...', '.aaaaaaaaaa.', '.aaaaaaaaaa.', 'aaaaaaaaaaaa', 'aaaaaaaaaaaa', 'aaaaaaaaaaaa', 'asaaaaaaaasa', '.ssssssssss.', '..dddddddd..'],
    eyes: [[3, 4], [8, 4]],
    mouth: [5, 6],
    cheeks: [[1, 6], [10, 6]],
  },
  byte: {
    pal: { a: '#8fb3d9', s: '#6d93bd', c: '#f0b44c' },
    body: ['.....c......', '.....a......', '.aaaaaaaaaa.', '.awwwwwwwwa.', '.awwwwwwwwa.', '.awwwwwwwwa.', '.aaaaaaaaaa.', '..aaaaaaaa..', '..as....sa..', '..dddddddd..'],
    eyes: [[3, 4], [7, 4]],
    mouth: [5, 5],
    screen: true,
  },
  pip: {
    pal: { a: '#f2c14e', s: '#d9a32e', c: '#f08a4b' },
    body: ['....aaaa....', '...aaaaaa...', '..aaaaaaaa..', '..aaaaaaaacc', '.aaaaaaaaa..', 'aaaaaaaaaa..', 'aassaaaaaa..', '.aaaaaaaa...', '...c..c.....', '..dddddddd..'],
    eyes: [[4, 2], [7, 2]],
    mouth: null,
  },
  tuft: {
    pal: { a: '#a7c98a', s: '#86ad6a', c: '#e9a0a0' },
    body: ['.a........a.', '.aa......aa.', '.aaaaaaaaaa.', 'aaaaaaaaaaaa', 'aaaaaaaaaaaa', 'aaaaaaaaaaaa', 'aaaaaaaaaaaa', '.aaaaaaaaaa.', '.as.as.as.a.', '..dddddddd..'],
    eyes: [[3, 4], [8, 4]],
    mouth: [5, 6],
    cheeks: [[1, 6], [10, 6]],
  },
};

/** The drawing's `face()`: stamps a mood's eyes, mouth and cheeks on a copy of the body. */
export function face(g: string[][], p: PixelPet, kind: Face) {
  const put = (x: number, y: number, ch: string) => {
    if (y >= 0 && y < g.length && x >= 0 && x < COLS) g[y][x] = ch;
  };
  const [[ax, ay], [bx, by]] = p.eyes;
  for (const [x, y] of [
    [ax, ay],
    [bx, by],
  ]) {
    if (kind === 'sleep') {
      put(x, y + 1, 'k');
      put(x + 1, y + 1, 'k');
    } else if (kind === 'happy') {
      put(x, y + 1, 'k');
      put(x + 1, y, 'k');
      put(x + 2, y + 1, 'k');
    } else if (kind === 'sad') {
      put(x, y + 1, 'k');
      put(x + 1, y + 1, 'k');
    } else if (kind === 'look') {
      put(x + 1, y, 'k');
      put(x + 1, y + 1, 'k');
      put(x, y + 1, 'k');
    } else if (kind === 'focus') {
      put(x, y + 1, 'k');
      put(x + 1, y + 1, 'k');
    } else {
      put(x, y, 'k');
      put(x + 1, y, 'k');
      put(x, y + 1, 'k');
      put(x + 1, y + 1, 'k');
      if (!p.screen) put(x, y, 'w');
    }
  }
  if (p.mouth) {
    const [mx, my] = p.mouth;
    if (kind === 'happy' || kind === 'open') {
      put(mx, my, 'k');
      put(mx + 1, my, 'k');
    } else if (kind === 'sad') {
      if (p.screen) {
        put(mx, my, 'k');
        put(mx + 1, my, 'k');
      } else {
        put(mx, my, 'k');
        put(mx + 1, my, 'k');
        put(mx - 1, my + 1, 'k');
        put(mx + 2, my + 1, 'k');
      }
    } else if (kind !== 'sleep') put(mx, my, 'k');
  }
  if (p.cheeks && (kind === 'happy' || kind === 'look' || kind === 'open')) for (const [x, y] of p.cheeks) put(x, y, 'c');
}

/** A built-in pet's grid for a mood: ten rows of twelve cells. */
export function builtInGrid(name: BuiltIn, mood: Mood): string[] {
  const p = PETS[name];
  const g = p.body.map((r) => r.split(''));
  face(g, p, FACE_OF[mood]);
  return g.map((r) => r.join(''));
}
