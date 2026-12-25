// A project's memory (docs/MEMORY.md): the TypeScript rules give the same bytes as lumen-proto's, on the cases in
// fixtures/memory/cases.json (written from the Rust rules).
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { MEMORY_HEADING, MEMORY_OFF_CHANGE, bytes, memoryBlock, memoryChange, noteText, takeOffers } from '../src/lib/memory-text';

const file = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../fixtures/memory/cases.json');
const cases = JSON.parse(fs.readFileSync(file, 'utf8'));

describe('memory rules', () => {
  it('the heading and the off change are the same text', () => {
    expect(MEMORY_HEADING).toBe(cases.outputs.heading);
    expect(MEMORY_OFF_CHANGE).toBe(cases.outputs.off);
  });
  cases.inputs.blocks.forEach((notes: never[], i: number) => {
    it(`block ${i}`, () => {
      const r = memoryBlock(notes);
      const want = cases.outputs.blocks[i];
      expect(r.block).toBe(want.block);
      expect(r.ids).toEqual(want.ids);
      expect(r.left).toBe(want.left);
      expect(bytes(r.block)).toBe(want.bytes);
    });
  });
  cases.inputs.changes.forEach((c: [[string, string][], [string, string][]], i: number) => {
    it(`change ${i}`, () => expect(memoryChange(c[0], c[1])).toBe(cases.outputs.changes[i]));
  });
  cases.inputs.replies.forEach((r: string, i: number) => {
    it(`reply ${i}`, () => expect(takeOffers(r)).toEqual(cases.outputs.replies[i]));
  });
  it('note text is trimmed and checked', () => {
    expect(noteText('  a\r\nb \r')).toEqual({ text: 'a\nb' });
    expect(noteText('   ')).toEqual({ error: 'empty' });
    expect(noteText('x'.repeat(2001))).toEqual({ error: 'long' });
    expect(noteText('日'.repeat(2000))).toEqual({ text: '日'.repeat(2000) });
    expect(noteText('a\u0007b')).toEqual({ error: 'control' });
  });
});
