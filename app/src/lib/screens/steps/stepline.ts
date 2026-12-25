// r17-subagents: a step's words, one function for the thread's own steps and for a sub-agent's steps in its card, so
// the two never drift apart (Sam: "the subagent tooling … doesnt have proper visuals"). An MCP call reads with its
// server first ("Lumen theme", r16-mcp); Claude Code's own tools for its helpers read in words (ToolSearch a quiet
// "Looked up tools", SendMessage "Messaged general-purpose", TaskOutput "Checked on a helper"); a failed tool call says
// it failed. Repeated identical calls fold into one row with a count (`foldKey`).
import type { Step } from '../../protocol/types';
import { mcpOf, shortServer } from '../../mcp-step';
import { stepWords } from '../../words';
import { WSL } from '../../words-stepline';
import { thoughtLine } from './thought';
import { WS27 } from '../../words-r27-steer';

export interface StepLine {
  verb: string;
  obj?: string;
  mono: boolean;
  /** After the object: "failed", in the failure's colour. */
  tail?: string;
  /** Bookkeeping, drawn muted (ToolSearch). */
  quiet?: boolean;
  /** Shown muted after the words, in place of the step's own detail. */
  note?: string;
  /** r18-stream: the words carry the step's time ("Thought for 12s"), so the time column stays empty. */
  timed?: boolean;
}

/** A tool's name as words: an MCP tool's as its server and tool ("Lumen theme"), any other as it is. */
export function toolName(raw: string): string {
  const u = mcpOf({ kind: 'tool', title: raw });
  return u ? `${shortServer(u.server)} ${u.tool}` : raw;
}

/** What ToolSearch looked up, from its query (`select:mcp__lumen__theme,SendMessage`, or words). */
function looked(q: string | undefined): string | undefined {
  const t = (q ?? '').trim();
  if (!t) return undefined;
  const sel = /^select:(.+)$/.exec(t);
  return sel ? sel[1].split(',').map((x) => toolName(x.trim())).filter(Boolean).join(', ') : t;
}

export function stepLine(s: Step): StepLine {
  const running = s.state === 'running';
  // r27-steer (Sam's 98): what the agent told a helper while it worked (`steer_helper`), where its card isn't in this
  // part of the reply: one quiet line, its words after it.
  if (s.told) return { verb: WS27.told(s.title ?? WSL.aHelper), mono: false, quiet: true, note: s.detail };
  // r18-stream: a thought is one short line, its title or its time; never its thinking cut short after it.
  if (s.kind === 'think' && s.state !== 'stopped') return { ...thoughtLine(s), mono: false, note: '' };
  if (s.kind === 'tool' && s.state !== 'stopped') {
    if (s.state === 'ok' && s.title === 'Question' && s.answer) {
      return { verb: 'Asked', obj: s.detail ? `“${s.detail}”` : 'a question', mono: false, note: '' };
    }
    const failed = s.state === 'failed' ? WSL.failed : undefined;
    const u = mcpOf(s);
    if (u) return { verb: shortServer(u.server), obj: u.tool, mono: false, tail: failed };
    switch (s.title) {
      case 'ToolSearch':
        return { verb: running ? WSL.lookingUp : WSL.lookedUp, mono: false, quiet: true, note: looked(s.detail), tail: failed };
      case 'SendMessage':
        return { verb: running ? WSL.messaging : WSL.messaged, obj: s.command || WSL.aHelper, mono: false, note: s.detail, tail: failed };
      case 'TaskOutput':
      case 'AgentOutputTool':
      case 'BashOutput':
        return { verb: running ? WSL.checking : WSL.checked, mono: false, quiet: true, tail: failed };
      case 'TaskStop':
      case 'KillShell':
      case 'KillBash':
        return { verb: running ? WSL.stopping : WSL.stoppedOne, mono: false, tail: failed };
    }
    if (failed) return { verb: s.title ?? WSL.aTool, mono: false, tail: failed };
  }
  return s.kind === 'search' && s.title && s.state !== 'stopped' ? { verb: stepWords(s).verb, obj: s.title, mono: true } : stepWords(s);
}

/** Steps that fold into one row when they come one after another: the same tool call, ended the same way. */
export function foldKey(s: Step): string | null {
  if (s.kind !== 'tool' || s.state === 'running' || !s.title) return null;
  return `${s.title}\u0000${s.state}`;
}

/** A line of Markdown as plain words, for a one-line summary (the Done line): its marks taken off, a link its text. */
export const plainLine = (t: string) =>
  t
    .replace(/^#{1,6}\s+/, '')
    .replace(/!?\[([^\]]*)\]\([^)]*\)/g, '$1')
    .replace(/(\*\*|__)(.+?)\1/g, '$2')
    .replace(/(^|[^\w*])[*_]([^*_\s][^*_]*?)[*_](?=[^\w*]|$)/g, '$1$2')
    .replace(/`([^`]*)`/g, '$1');

/** Claude Code's hand-back wrapper, read apart in the app too, for a reply saved before the engine did it. */
export function cleanHandBack(text: string | undefined): { text: string; tools: string[]; tokens?: number; toolUses?: number; ms?: number } {
  let t = text ?? '';
  const out: { text: string; tools: string[]; tokens?: number; toolUses?: number; ms?: number } = { text: '', tools: [] };
  t = t.replace(/<tools-used-before-summary>([\s\S]*?)<\/tools-used-before-summary>/, (_, inner: string) => {
    out.tools = inner.split(/[,\s]+/).filter(Boolean).slice(0, 20);
    return '';
  });
  t = t.replace(/<usage>([\s\S]*?)<\/usage>/g, (_, inner: string) => {
    const n = (k: RegExp) => {
      const m = k.exec(inner);
      return m ? Number(m[1].replace(/_/g, '')) : undefined;
    };
    out.tokens = n(/(?:subagent_tokens|total_tokens|tokens):\s*([\d_]+)/);
    out.toolUses = n(/tool_uses:\s*([\d_]+)/);
    out.ms = n(/duration_ms:\s*([\d_]+)/);
    return '';
  });
  out.text = t
    .split('\n')
    .filter((l) => {
      const x = l.trim();
      return !x.startsWith('[Subagent hand-back]') && !(x.startsWith('agentId: ') && (x.includes('(for resuming') || x.split(/\s+/).length === 2));
    })
    .join('\n')
    .trim();
  return out;
}
