// Round 18 (lane marks): a theme's own agent marks (lumen-proto marks.rs, the one schema). One mark for every agent
// Lumen knows (agents.json), all drawn the same way: square pixel grids of one size, or SVG paths on one grid in one
// stroke. Each has its ink in each mode; bot (Lumi's and every bot's face) takes the bot's own colour.
export type MarkKind = 'pixel' | 'path';
export interface ThemeMark {
  rows?: string[];
  d?: string;
  ink?: { light: string; dark: string };
}
export interface ThemeMarks {
  kind: MarkKind;
  grid: number;
  /** Path sets only: one stroke width for every mark (0 or left out: filled). */
  stroke?: number;
  agents: Record<string, ThemeMark>;
}
