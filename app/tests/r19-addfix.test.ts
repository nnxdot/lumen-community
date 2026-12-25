// Round 19, lane addfix: an add-on's command request reads on a row as an agent's does, naming the add-on, and the
// message box never tries to answer it (the engine takes only Allow or Deny for it).
import { describe, expect, it } from 'vitest';
import { rowLabel, subline } from '../src/lib/words';
import { addonRequest, waitingRequest } from '../src/lib/screens/thread/answer-box';
import type { App } from '../src/lib/state/app.svelte';

const req = (id: string, addon?: string) => ({ type: 'request', id, threadId: 't1', at: 1, tool: 'run', command: 'npm test', scopes: ['once'], ...(addon ? { addon } : {}) });
const app = (pending: unknown[]) => ({ detail: { id: 't1', pending }, answers: new Map() }) as unknown as App;

describe('an add-on request on a row', () => {
  it('names the add-on: "Run tests asks to run npm test"', () => {
    expect(rowLabel('request', { tool: 'run', detail: 'npm test', addon: 'Run tests' })).toEqual({ kind: 'request', tone: 'amber', word: 'Run tests asks to run', rest: 'npm test', mono: true });
    expect(subline('request', 'Claude Code', { tool: 'run', detail: 'npm test', addon: 'Run tests' })).toBe('Run tests wants to run npm test');
  });
  it("an agent's request is as before", () => {
    expect(rowLabel('request', { tool: 'run', detail: 'npm test' })?.word).toBe('Asks to run');
  });
  it('a name with signs in it is taken as words, never as a pattern', () => {
    expect(rowLabel('request', { tool: 'edit', detail: 'a.rs', addon: 'C++ (beta)' })?.word).toBe('C++ (beta) asks to edit');
  });
});

describe('the message box under an add-on request', () => {
  it('never answers it; it says to use Allow or Deny', () => {
    const a = app([req('q1', 'Run tests')]);
    expect(waitingRequest(a, 't1')).toBeUndefined();
    expect(addonRequest(a, 't1')?.id).toBe('q1');
  });
  it("an agent's request first is still the one the box answers", () => {
    const a = app([req('q0'), req('q1', 'Run tests')]);
    expect(waitingRequest(a, 't1')?.id).toBe('q0');
  });
});
