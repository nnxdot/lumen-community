// Round 24, lane pets: Import a pet from her own picture or sprite sheet. Read on this device only, from the file she
// chose; nothing is fetched. What is kept is a small PNG made here (each mood one row of at most FRAMES_MAX frames, each
// frame at most FRAME_H high), never the file itself.
//
// Three layouts are known:
//   codex    8 columns x 9 rows of 192 x 208 frames (or that grid at another scale), each row a mood, as Codex lays its
//            pets out. Lumen knows only the layout: it never downloads or reads Codex's or Claude Code's own pet art
//            or their caches; she brings a file of her own.
//   rows     six rows of square-ish frames, one row for each mood in Lumen's order.
//   single   any other picture: one frame, the same for every mood (the motion still follows the thread).
// Which of a Codex sheet's nine rows stands for each mood is hers to choose on the import sheet (`rowsFor`).
import { FRAMES_MAX, SHEET_MAX, type PetSheet } from './format';
import { MOODS } from './sprites';

/** The most a chosen file may weigh. */
export const FILE_MAX = 12 * 1024 * 1024;
/** A kept frame's height at most, in pixels (drawn at 40 px, so twice that keeps it sharp on a 2x screen). */
export const FRAME_H = 80;

export type Layout =
  | { kind: 'codex'; cols: 8; rows: 9; fw: number; fh: number }
  | { kind: 'rows'; cols: number; rows: 6; fw: number; fh: number }
  | { kind: 'single'; cols: 1; rows: 1; fw: number; fh: number };

/** The picture types an import takes, by their first bytes (the name and the type the system gives are not trusted). */
export function pictureKind(head: Uint8Array): 'png' | 'jpeg' | 'webp' | 'gif' | null {
  const b = (i: number) => head[i];
  if (head.length >= 8 && b(0) === 0x89 && b(1) === 0x50 && b(2) === 0x4e && b(3) === 0x47 && b(4) === 0x0d && b(5) === 0x0a && b(6) === 0x1a && b(7) === 0x0a) return 'png';
  if (head.length >= 3 && b(0) === 0xff && b(1) === 0xd8 && b(2) === 0xff) return 'jpeg';
  if (head.length >= 12 && String.fromCharCode(...head.slice(0, 4)) === 'RIFF' && String.fromCharCode(...head.slice(8, 12)) === 'WEBP') return 'webp';
  if (head.length >= 6 && /^GIF8[79]a$/.test(String.fromCharCode(...head.slice(0, 6)))) return 'gif';
  return null;
}

/** Why a chosen file can't be a pet, or null when it may be read. */
export function refuseFile(size: number, head: Uint8Array): string | null {
  if (size <= 0) return 'empty';
  if (size > FILE_MAX) return 'big';
  if (!pictureKind(head)) return 'kind';
  return null;
}

/** The layout of a picture by its size. */
export function layoutOf(w: number, h: number): Layout {
  // Codex's grid: 8 x 9 frames of 192 x 208, at any whole scale of the frame.
  if (w % 8 === 0 && h % 9 === 0) {
    const fw = w / 8;
    const fh = h / 9;
    if (Math.abs(fw / fh - 192 / 208) < 0.01 && fw >= 16) return { kind: 'codex', cols: 8, rows: 9, fw, fh };
  }
  // Six rows of frames close to square.
  if (h % 6 === 0 && h >= 6 * 8) {
    const fh = h / 6;
    const cols = Math.round(w / fh);
    if (cols >= 1 && cols <= 16 && w % cols === 0 && Math.abs(w / cols / fh - 1) <= 0.25) return { kind: 'rows', cols, rows: 6, fw: w / cols, fh };
  }
  return { kind: 'single', cols: 1, rows: 1, fw: w, fh: h };
}

/** Which source row each mood takes at first: the first six, in order (she can change each on the import sheet). */
export function rowsFor(l: Layout): number[] {
  if (l.kind === 'single') return MOODS.map(() => 0);
  return MOODS.map((_, i) => Math.min(i, l.rows - 1));
}

/** How many frames of a row are drawn: the frames up to the last that has anything in it, at most FRAMES_MAX.
 *  `filled[i]` is how many visible pixels frame i holds. */
export function framesInRow(filled: readonly number[]): number {
  let last = 0;
  filled.forEach((n, i) => {
    if (n > 0) last = i + 1;
  });
  return Math.max(1, Math.min(FRAMES_MAX, last));
}

/** The kept frame's size: the source frame scaled down (never up) to FRAME_H high, at least 8 px each way. */
export function keptSize(fw: number, fh: number, maxH = FRAME_H): { w: number; h: number } {
  const k = Math.min(1, maxH / fh);
  return { w: Math.max(8, Math.round(fw * k)), h: Math.max(8, Math.round(fh * k)) };
}

// ---------- in the browser ----------

export interface Read {
  layout: Layout;
  bitmap: ImageBitmap;
}

/** Reads her file into a picture (refusing anything that isn't one). */
export async function readPicture(file: File): Promise<Read | { error: string }> {
  const head = new Uint8Array(await file.slice(0, 16).arrayBuffer());
  const why = refuseFile(file.size, head);
  if (why) return { error: why };
  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(file);
  } catch {
    return { error: 'unreadable' };
  }
  if (bitmap.width < 8 || bitmap.height < 8 || bitmap.width > 8192 || bitmap.height > 8192) {
    bitmap.close();
    return { error: 'size' };
  }
  return { layout: layoutOf(bitmap.width, bitmap.height), bitmap };
}

/** Makes the kept sheet: for each mood the chosen source row, its frames scaled down, one row each. */
export function makeSheet(r: Read, rows: number[]): PetSheet | null {
  const { layout: l, bitmap } = r;
  for (const maxH of [FRAME_H, 64, 48, 32]) {
    const { w, h } = keptSize(l.fw, l.fh, maxH);
    const counts = rows.map((row) => framesInRow(rowFill(bitmap, l, row)));
    const cols = Math.max(...counts);
    const c = document.createElement('canvas');
    c.width = w * cols;
    c.height = h * MOODS.length;
    const g = c.getContext('2d');
    if (!g) return null;
    g.imageSmoothingEnabled = l.fw > w * 2;
    rows.forEach((row, m) => {
      for (let i = 0; i < counts[m]; i++) g.drawImage(bitmap, i * l.fw, row * l.fh, l.fw, l.fh, i * w, m * h, w, h);
    });
    const png = c.toDataURL('image/png');
    if (png.length <= SHEET_MAX) return { png, frameW: w, frameH: h, frames: counts };
  }
  return null;
}

/** How many visible pixels each frame of a source row holds, read at a small size. */
function rowFill(bitmap: ImageBitmap, l: Layout, row: number): number[] {
  const s = 16;
  const c = document.createElement('canvas');
  c.width = s * l.cols;
  c.height = s;
  const g = c.getContext('2d', { willReadFrequently: true });
  if (!g) return [1];
  g.drawImage(bitmap, 0, row * l.fh, l.fw * l.cols, l.fh, 0, 0, s * l.cols, s);
  const d = g.getImageData(0, 0, s * l.cols, s).data;
  const out = new Array(l.cols).fill(0);
  for (let y = 0; y < s; y++) for (let x = 0; x < s * l.cols; x++) if (d[(y * s * l.cols + x) * 4 + 3] > 24) out[Math.floor(x / s)]++;
  return out;
}
