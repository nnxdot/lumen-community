// Round 16, lane mcp (Sam: "add a little visual that shows which mcp it used"): which MCP server a tool step came from.
// Every driver names an MCP tool call `mcp__<server>__<tool>` in the step's title (Claude Code and Pi by their own
// names; Codex, Cursor and OpenCode's Lumen tools as the engine writes them; the Demo agent too). The raw name stays the
// step's title and the chip's tip.
import type { Step } from './protocol/types';
import { mcp } from './tools/servers.svelte';

export type McpUse = { server: string; tool: string; raw: string; lumen: boolean; rawServer: string; rawTool: string };

const RE = /^mcp__(.+?)__(.+)$/;

/** Server names compared as the agents write them: `-` and `_` alike, any case. */
const same = (a: string, b: string) => a.replace(/-/g, '_').toLowerCase() === b.replace(/-/g, '_').toLowerCase();

/** The server and tool of an MCP step, in plain words; `null` for any other step. */
export function mcpOf(s: Pick<Step, 'kind' | 'title'>): McpUse | null {
  if (s.kind !== 'tool' || !s.title) return null;
  const m = RE.exec(s.title);
  if (!m) return null;
  const [, raw, tool] = m;
  const lumen = raw === 'lumen';
  // Her name for it, as she wrote it in Settings → Tools, where this device has read the list; else the agent's own.
  const hers = lumen ? undefined : mcp.servers.find((x) => same(x.name, raw))?.name;
  return { server: lumen ? 'Lumen' : (hers ?? raw), tool: tool.replace(/[_-]+/g, ' ').trim(), raw: s.title, lumen, rawServer: raw, rawTool: tool };
}

/** The server's own picture for a step (Sam: "use its icons for the mcps"): the tool's own where it has one, else its
 *  server's, for the look on screen; `null` where it gave none (the plug, or Lumen's mark, then). A `data:` URI the
 *  engine checked, shown only as an image. */
export function iconFor(u: McpUse, dark: boolean): string | null {
  if (u.lumen) return null;
  const s = mcp.icons.find((x) => same(x.server, u.rawServer));
  if (!s) return null;
  const pick = (i: { light?: string; dark?: string } | undefined) => (i ? ((dark ? i.dark : undefined) ?? i.light ?? null) : null);
  const t = s.tools?.find((x) => x.tool === u.rawTool || same(x.tool, u.rawTool));
  const src = pick(t?.icon) ?? pick(s.icon);
  return src && /^data:image\/(png|jpeg|webp|svg\+xml);base64,/.test(src) ? src : null;
}

/** How many MCP calls a turn made to each server, in the order first used, with one of its calls (for its picture).
 *  Denied calls are not counted. */
export function mcpTally(steps: Step[]): { server: string; n: number; use: McpUse }[] {
  const out = new Map<string, { n: number; use: McpUse }>();
  for (const s of steps) {
    const u = s.state === 'denied' ? null : mcpOf(s);
    if (u) out.set(u.server, { n: (out.get(u.server)?.n ?? 0) + 1, use: out.get(u.server)?.use ?? u });
  }
  return [...out].map(([server, v]) => ({ server, n: v.n, use: v.use }));
}

/** A server's name as a step's first word: a long one shortened, as a long path is (its whole name is the tip). */
export const shortServer = (server: string) => (server.length > 24 ? server.slice(0, 22) + '…' : server);

export const WMCP = {
  calls: (n: number, server: string) => `${n} ${n === 1 ? 'call' : 'calls'} to ${server}`,
};
