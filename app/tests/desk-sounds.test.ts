import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import type { AlertSettings, AttentionKind, RunState, ThreadShell } from '../src/lib/protocol/types';
import { cues, inQuietHours, readSounds, transition } from '../src/lib/notify/sound-kit';

function shell(run: RunState, kind: AttentionKind, extra: Partial<ThreadShell> = {}): ThreadShell {
  return { id: 'thread', machineId: 'computer', title: '', agentId: 'fake', access: 'acceptEdits', createdAt: 1, updatedAt: 2,
    run, attention: { kind, at: 2 }, unread: false, done: false, queued: 0, ...extra };
}

describe('Desk sounds', () => {
  const work = shell('working', 'working');
  const finished = shell('idle', 'finished');

  it('defaults to silent and sanitizes saved settings', () => {
    for (const raw of [null, 'bad', 'null', '{"enabled":"true"}']) expect(readSounds(raw).enabled).toBe(false);
    expect(readSounds('{"enabled":true,"volume":140,"muted":["reply","reply","missing"]}')).toEqual({ enabled: true, volume: 100, muted: ['reply'] });
    expect(readSounds('{"volume":0}').volume).toBe(0);
  });

  it('uses the local clock, including across midnight and during Pause', () => {
    const s: AlertSettings = { kinds: { request: true, question: true, failure: true, review: true }, paused: false, quiet: { from: 1320, to: 420 } };
    for (const h of [22, 23, 0, 6]) expect(inQuietHours(s, new Date(2026, 1, 1, h))).toBe(true);
    expect(inQuietHours(s, new Date(2026, 1, 1, 7))).toBe(false);
    expect(inQuietHours({ ...s, paused: true }, new Date(2026, 1, 1, 12))).toBe(true);
  });

  it('differentiates a reply, review, failure and helper', () => {
    expect(transition(work, finished, 10)).toBe('reply');
    expect(transition(work, shell('idle', 'review'), 10)).toBe('reply');
    expect(transition(work, shell('failed', 'failure'), 10)).toBe('failed');
    expect(transition(work, { ...finished, sideOf: { kind: 'helper', threadId: 'parent' } }, 10)).toBe('helper');
  });

  it('only asks once per new request or question', () => {
    for (const kind of ['request', 'question'] as const) {
      const ask = shell('waiting', kind);
      expect(transition(work, ask, 10)).toBe('ask');
      expect(transition(ask, ask, 10)).toBeUndefined();
      expect(transition(ask, { ...ask, attention: { kind, at: 3, pendingId: 'next' } }, 10)).toBe('ask');
    }
  });

  it('ignores initial loads, repeated updates, manual stops and quiet threads', () => {
    expect(transition(undefined, finished, 10)).toBeUndefined();
    expect(transition(finished, finished, 10)).toBeUndefined();
    for (const s of [work, shell('idle', 'stopped'), { ...finished, archived: true }, { ...finished, done: true },
      { ...finished, snoozedUntil: 11 }, shell('idle', 'finished', { sideOf: { threadId: 'p', kind: 'name' } })]) {
      expect(transition(work, s, 10)).toBeUndefined();
    }
  });

  it('ships a short mono PCM recording per cue', () => {
    for (const { id } of cues) {
      const wav = readFileSync(new URL('../src/lib/notify/audio/' + id + '.wav', import.meta.url));
      expect(wav.toString('ascii', 0, 4)).toBe('RIFF');
      expect(wav.readUInt16LE(22)).toBe(1);
      expect(wav.readUInt32LE(24)).toBe(32000);
      expect(wav.length).toBeLessThan(45000);
    }
  });
});
