// Round 17 (Sam: "Agent visuals should swap to the custom ones when in Phosphor themes"): under pixel icons every
// agent's mark is its 9x9 mascot, in its own ink, wherever ui/AgentIcon.svelte draws a mark. Loaded with the pixel
// icons (phosphor/look.svelte.ts), never in the first script.
//
// Round 18 (lane marks): the mascots are now Phosphor's set of agent marks, written as any theme's set is
// (marks/phosphor.json, lumen-proto marks.rs): old Lumen's own (Compose/shared/.../ui/PixelIcons.kt, "The agents'
// mascots", copied row for row: Claude, Codex, Gemini, OpenCode, Cursor, Antigravity, Muse, ACP and Copilot), the
// ones drawn for Next on the same grid (Devin, Pi, the Demo agent, Goose, Qwen, Kimi, Vibe, Kiro and OpenHands), and
// the bot face, with old Lumen's screen and print inks. A theme on pixel icons that gives no set of its own wears it.
import SET_FILE from '../marks/phosphor.json';
import type { ThemeMarks } from '../marks/types';
import { pixelPath } from '../marks/draw.svelte';

export const SET = SET_FILE as ThemeMarks;
export const MARK_PATHS: Record<string, string> = Object.fromEntries(Object.entries(SET.agents).map(([k, m]) => [k, pixelPath(m.rows ?? [])]));
export const MARK_KEYS = Object.keys(SET.agents).filter((k) => k !== 'bot');
export const BOT_ROWS = SET.agents.bot.rows ?? [];
export const BOT_PATH = MARK_PATHS.bot;
