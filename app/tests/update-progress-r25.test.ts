// Round 25, lane fix, item 3 (Sam: "when theres an update for anything theres no progress bar or anything"): where an
// update stands once started, and the row naming builds where the versions are alike ("0.1.0 → 0.1.0").
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import type * as P from '../src/lib/protocol/types';
import { barred, jobProgress, lumenProgress, versionsLine } from '../src/lib/agents-there/progress';
import { lumenItem } from '../src/lib/agents-there/rules';

const U = (o: Partial<P.UpdateState> = {}): P.UpdateState => ({ setUp: true, carrier: 'app', version: '0.1.0', build: 14, auto: true, first: false, phase: 'idle', ...o });
const OFFER: P.UpdateOffer = { version: '0.1.0', build: 15, notes: '', size: 91_234_567 };
const mac: P.Machine = { id: 'm1', name: 'Sams-Mac-Mini', os: 'mac', online: true, self: true };
const job = (o: Partial<P.AgentJob>): P.AgentJob => ({ id: 'j', agentId: 'codex', kind: 'update', state: 'working', startedAt: 0, steps: [], ...o });

describe('the row names the builds', () => {
  it('says build 14 → build 15 where both are 0.1.0', () => {
    const i = lumenItem(mac, U({ phase: 'ready', offer: OFFER }))!;
    expect(i.fromBuild).toBe(14);
    expect(i.toBuild).toBe(15);
    expect(versionsLine({ version: i.from, build: i.fromBuild }, { version: i.to, build: i.toBuild })).toBe('build 14 → build 15');
  });
  it('keeps the versions where they differ, and a lone one with its build', () => {
    expect(versionsLine({ version: '1.0.9', build: 9 }, { version: '1.1.0', build: 10 })).toBe('1.0.9 → 1.1.0');
    expect(versionsLine({ version: '0.1.0', build: 15 })).toBe('0.1.0 (build 15)');
  });
  it('the list draws it from the builds (UpdatesList.svelte)', () => {
    const s = fs.readFileSync(path.join(__dirname, '../src/lib/agents-there/UpdatesList.svelte'), 'utf8');
    expect(s).toMatch(/versionsLine\(\{ version: i\.from, build: i\.fromBuild \}/);
  });
});

describe("Lumen's own update under way", () => {
  it('nothing before it starts (the row keeps its key)', () => {
    expect(lumenProgress(U({ phase: 'ready', offer: OFFER }))).toBeNull();
    expect(lumenProgress(U())).toBeNull();
    expect(lumenProgress(U({ setUp: false, phase: 'downloading' }))).toBeNull();
  });
  it('downloading: a bar that moves without a share, with the size', () => {
    const p = lumenProgress(U({ phase: 'downloading', offer: OFFER }))!;
    expect(p.stage).toBe('downloading');
    expect(p.percent).toBeUndefined();
    expect(p.words).toBe('Downloading 91 MB…');
    expect(barred(p.stage)).toBe(true);
  });
  it('downloading with a share where the state carries one', () => {
    const p = lumenProgress({ ...U({ phase: 'downloading', offer: OFFER }), progress: { done: 45_617_283, total: 91_234_567 } } as P.UpdateState)!;
    expect(p.percent).toBe(50);
    expect(p.words).toBe('Downloading · 50%');
  });
  it('the app restarts to install; a lone engine installs', () => {
    expect(lumenProgress(U({ phase: 'installing', offer: OFFER }))).toMatchObject({ stage: 'restarting', words: 'Restarting to install…' });
    expect(lumenProgress(U({ carrier: 'engine', phase: 'installing', offer: OFFER }))).toMatchObject({ stage: 'installing', words: 'Installing…' });
  });
  it('waiting for turns to end: here when its shell waits, there when it was asked', () => {
    expect(lumenProgress(U({ phase: 'ready', offer: OFFER }), { waiting: true, turns: 2 })).toMatchObject({ stage: 'waiting', words: 'Restarts when 2 turns end' });
    expect(lumenProgress(U({ phase: 'ready', offer: OFFER, restartAsked: 1 }), { computer: 'studio-mac' })).toMatchObject({ stage: 'waiting', words: 'Restarts when its turns end on studio-mac' });
    expect(barred('waiting')).toBe(false);
  });
  it('failed with the reason', () => {
    expect(lumenProgress(U({ phase: 'failed', offer: OFFER, error: 'the download failed' }))).toMatchObject({ stage: 'failed', words: 'Failed: the download failed' });
  });
});

describe("an agent's update job", () => {
  it('its step at work in its own words, a bar without a share for one step', () => {
    const p = jobProgress(job({ steps: [{ id: 'u', title: 'Update Codex', state: 'working' }] }))!;
    expect(p).toMatchObject({ stage: 'installing', words: 'Update Codex…' });
    expect(p.percent).toBeUndefined();
  });
  it('a share of its steps where it has several', () => {
    const p = jobProgress(job({ steps: [{ id: 'a', title: 'Download', state: 'done' }, { id: 'b', title: 'Install', state: 'working' }, { id: 'c', title: 'Check', state: 'waiting' }] }))!;
    expect(p.words).toBe('Install…');
    expect(p.percent).toBe(33);
  });
  it('failed with its words; nothing once done, or for another kind of job', () => {
    expect(jobProgress(job({ state: 'failed', words: "couldn't write to its folder" }))).toMatchObject({ stage: 'failed', words: "Failed: couldn't write to its folder" });
    expect(jobProgress(job({ state: 'done' }))).toBeNull();
    expect(jobProgress(job({ kind: 'install' }))).toBeNull();
    expect(jobProgress(undefined)).toBeNull();
  });
});

describe('the bar (ui/UpdBar.svelte)', () => {
  const s = fs.readFileSync(path.join(__dirname, '../src/lib/ui/UpdBar.svelte'), 'utf8');
  it('is a progress bar, its colours from the theme, still under reduced motion and Effects: Off', () => {
    expect(s).toMatch(/role="progressbar"/);
    expect(s).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(s).toMatch(/prefers-reduced-motion: reduce[\s\S]*animation: none/);
    expect(s).toMatch(/data-effects='off'\]\) \.ubr \{\s*animation: none/);
    // moves by transform alone
    expect(s.match(/@keyframes ub-slide \{[\s\S]*?\n  \}/)?.[0]).not.toMatch(/left|width|margin/);
  });
});
