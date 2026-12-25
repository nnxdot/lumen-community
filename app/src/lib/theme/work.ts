// Round 26 (lane look, item 42; Sam: "Allow themes to change the look of line under the row and glow on its icon,
// existing and new themes must not break"): a theme's working marks, the glow round a working row's picture and the
// line under its row (Settings → Appearance → Working threads picks which one shows). The same rules as the engine's
// (crates/lumen-proto/src/theme_work.rs); a part a theme leaves out is drawn as Next draws it, so a theme without
// `work` looks exactly as before. compile.ts puts a theme's choices on the page (custom properties and attributes on
// <html>) and styles/comet.css draws from them; the stylesheet layer reaches the same parts by their hooks, .wkl and
// .wkg (format.ts CSS_HOOKS).
import type { Theme } from '../protocol/types-themes';

export type WorkSpeed = 'still' | 'slow' | 'normal' | 'fast';
export interface ThemeWorkLine {
  /** "agent" (each agent's own colour, Next's) or a token name. */
  colour?: string;
  /** Pixels, 1 to 4 (Next's 2). */
  thickness?: number;
  speed?: WorkSpeed;
  shape?: 'round' | 'square';
}
export interface ThemeWorkGlow {
  colour?: string;
  /** Pixels, 1 to 4 (Next's 3). */
  thickness?: number;
  speed?: WorkSpeed;
  /** `comet`: Next's turning tail; `ring`: a whole ring that breathes. */
  shape?: 'comet' | 'ring';
}
export interface ThemeWork {
  line?: ThemeWorkLine;
  glow?: ThemeWorkGlow;
}

export const WORK_SPEEDS: readonly WorkSpeed[] = ['still', 'slow', 'normal', 'fast'];
export const WORK_THICKNESS: readonly [number, number] = [1, 4];
export const WORK_COLOUR_AGENT = 'agent';

/** Every reason a theme's working marks can't be used (theme_work.rs check_work); `tokens`: every token name. */
export function workProblems(t: Partial<Theme>, tokens: ReadonlySet<string>): string[] {
  const w = t.work;
  if (!w) return [];
  const out: string[] = [];
  const part = (name: 'line' | 'glow', p: ThemeWorkLine | ThemeWorkGlow | undefined, shapes: readonly string[]) => {
    if (!p) return;
    if (p.colour !== undefined && p.colour !== WORK_COLOUR_AGENT && !tokens.has(p.colour)) out.push(`work.${name}.colour "${p.colour}" must be "agent" (each agent's own colour) or a token name (theme get lumen lists them).`);
    const th = p.thickness;
    if (th !== undefined && !(typeof th === 'number' && Number.isInteger(th) && th >= WORK_THICKNESS[0] && th <= WORK_THICKNESS[1])) out.push(`work.${name}.thickness must be a whole number of pixels from ${WORK_THICKNESS[0]} to ${WORK_THICKNESS[1]}, not ${th}.`);
    if (p.speed !== undefined && !WORK_SPEEDS.includes(p.speed)) out.push(`work.${name}.speed must be still, slow, normal or fast.`);
    if (p.shape !== undefined && !shapes.includes(p.shape)) out.push(`work.${name}.shape must be ${shapes.join(' or ')}.`);
  };
  part('line', w.line, ['round', 'square']);
  part('glow', w.glow, ['comet', 'ring']);
  return out;
}

const tokenRef = (c: string | undefined) => (c && c !== WORK_COLOUR_AGENT && /^[a-z0-9-]+$/.test(c) ? `var(--color-${c})` : null);

/** A theme's working marks on the page: custom properties for the colour and the thickness, attributes for the speed
 *  and the shape (data-look-work-line, -work-line-shape, -work-glow, -work-glow-shape), each only where it says. */
export function workLook(w: ThemeWork | undefined): { props: string; attrs: Record<string, string> } {
  const props: string[] = [];
  const attrs: Record<string, string> = {};
  const lc = tokenRef(w?.line?.colour), gc = tokenRef(w?.glow?.colour);
  if (lc) props.push(`--wk-line-c: ${lc};`);
  if (gc) props.push(`--wk-glow-c: ${gc};`);
  const px = (n: number | undefined) => (typeof n === 'number' && Number.isFinite(n) ? `${Math.max(WORK_THICKNESS[0], Math.min(WORK_THICKNESS[1], Math.round(n)))}px` : null);
  const lh = px(w?.line?.thickness), gw = px(w?.glow?.thickness);
  if (lh) props.push(`--wk-line-h: ${lh};`);
  if (gw) props.push(`--wk-glow-w: ${gw};`);
  if (w?.line?.speed && w.line.speed !== 'normal') attrs['work-line'] = w.line.speed;
  if (w?.line?.shape === 'square') attrs['work-line-shape'] = 'square';
  if (w?.glow?.speed && w.glow.speed !== 'normal') attrs['work-glow'] = w.glow.speed;
  if (w?.glow?.shape === 'ring') attrs['work-glow-shape'] = 'ring';
  return { props: props.join(' '), attrs };
}
