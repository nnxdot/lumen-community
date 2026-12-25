// Round 24, lane pets (item 18; docs/reports/R24-PETS.md): the sprite renderer, the mood a thread's state gives, the
// importer's layouts and refusals, and the strict check of a pet an agent drew.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { BUILT_IN, builtInGrid, COLS, MOODS, PETS, ROWS } from '../src/lib/pets/sprites';
import { runs } from '../src/lib/pets/render';
import { baseMood, cheers, CHEER_MS, moodNow, type ThreadNow } from '../src/lib/pets/state';
import { checkPet, petId, readDrawn, PET_FORMAT, type PetFile } from '../src/lib/pets/format';
import { framesInRow, keptSize, layoutOf, pictureKind, refuseFile, rowsFor, FILE_MAX } from '../src/lib/pets/import';
import { readPrefs, PREFS_DEFAULT } from '../src/lib/pets/pets.svelte';
import { agentInk, agentToken } from '../src/lib/pets/tint';
import { standInAnswer } from '../src/lib/engine/mock/pets';

const T = (o: Partial<ThreadNow> = {}): ThreadNow => ({ run: 'idle', attention: 'none', done: false, ...o });
const idle = { typing: false, failSeen: false };

describe('the four pets, as drawn', () => {
  it('are Mochi, Byte, Pip and Tuft with the drawing’s palettes', () => {
    expect(BUILT_IN).toEqual(['mochi', 'byte', 'pip', 'tuft']);
    expect(PETS.mochi.pal).toEqual({ a: '#b79cf7', s: '#9a7ee8', c: '#f4a6c0' });
    expect(PETS.byte.pal.a).toBe('#8fb3d9');
    expect(PETS.pip.pal.a).toBe('#f2c14e');
    expect(PETS.tuft.pal.a).toBe('#a7c98a');
  });
  it('the drawing’s file still holds the same pets (a change there or here is seen)', () => {
    const f = path.resolve('tests/fixtures/composer-pets.html');
    if (!fs.existsSync(f)) return;
    const html = fs.readFileSync(f, 'utf8');
    for (const n of BUILT_IN) for (const r of PETS[n].body) expect(html).toContain(`'${r}'`);
  });
  it('every pet in every mood is a 12 x 10 grid of the known letters, each mood a different face', () => {
    for (const n of BUILT_IN) {
      const faces = new Set<string>();
      for (const m of MOODS) {
        const g = builtInGrid(n, m);
        expect(g).toHaveLength(ROWS);
        for (const r of g) expect(r).toMatch(/^[.asdkwc]{12}$/);
        faces.add(g.join('|'));
      }
      // watch and sleep differ; focus (work) and sad (fail) may share eyes but not the mouth, except Pip who has none.
      expect(faces.size).toBeGreaterThanOrEqual(n === 'pip' ? 4 : 5);
    }
  });
  it('the face is stamped as the drawing stamps it (Mochi asleep: closed eyes, no mouth)', () => {
    const g = builtInGrid('mochi', 'sleep');
    expect(g[5]).toBe('aaakkaaakkaa');
    expect(g[6]).toBe('aaaaaaaaaaaa');
    expect(builtInGrid('mochi', 'ask')[4]).toBe('aaawkaaawkaa');
  });
});

describe('the renderer', () => {
  it('joins a row’s runs and leaves the empty cells out', () => {
    expect(runs(['aaas........'])).toEqual([
      { x: 0, y: 0, w: 3, cls: 'pa' },
      { x: 3, y: 0, w: 1, cls: 'ps' },
    ]);
  });
  it('draws a whole pet in well under 120 rects, only from the known classes', () => {
    const r = runs(builtInGrid('tuft', 'done'));
    expect(r.length).toBeLessThan(60);
    expect(new Set(r.map((x) => x.cls))).toEqual(new Set(['pa', 'ps', 'pd', 'pk', 'pc']));
    expect(r.every((x) => x.x >= 0 && x.x + x.w <= COLS && x.y < ROWS)).toBe(true);
  });
  it('never draws a letter it doesn’t know', () => {
    expect(runs(['<!--X-->....'])).toEqual([]);
    expect(runs(['<b>a........'])).toEqual([{ x: 3, y: 0, w: 1, cls: 'pa' }]);
  });
});

describe('the mood is the thread’s own state', () => {
  it('asleep with nothing happening, watching while she types', () => {
    expect(baseMood(T(), idle)).toBe('sleep');
    expect(baseMood(undefined, idle)).toBe('sleep');
    expect(baseMood(T(), { ...idle, typing: true })).toBe('watch');
  });
  it('works while the agent works or waits on its helpers', () => {
    expect(baseMood(T({ run: 'working', attention: 'working' }), idle)).toBe('work');
    expect(baseMood(T({ run: 'waiting' }), { ...idle, typing: true })).toBe('work');
  });
  it('needs her for a request, a question or an add-on’s card, over work', () => {
    for (const a of ['request', 'question', 'addon'] as const) expect(baseMood(T({ run: 'working', attention: a }), idle)).toBe('ask');
  });
  it('droops on a failure until she has seen it, and not once it is marked done', () => {
    expect(baseMood(T({ run: 'failed', attention: 'failure' }), idle)).toBe('fail');
    expect(baseMood(T({ attention: 'failure' }), { typing: false, failSeen: true })).toBe('sleep');
    expect(baseMood(T({ attention: 'failure', done: true }), idle)).toBe('sleep');
    expect(baseMood(T({ attention: 'failure' }), { typing: true, failSeen: false })).toBe('watch');
  });
  it('cheers when work ends well, for a moment, then sleeps', () => {
    const w = T({ run: 'working', attention: 'working' });
    expect(cheers(w, T({ attention: 'review' }))).toBe(true);
    expect(cheers(w, T({ attention: 'finished' }))).toBe(true);
    expect(cheers(w, T({ run: 'failed', attention: 'failure' }))).toBe(false);
    expect(cheers(w, T({ attention: 'stopped' }))).toBe(false);
    expect(cheers(w, T({ attention: 'request' }))).toBe(false);
    expect(cheers(T(), T({ attention: 'review' }))).toBe(false);
    expect(moodNow('sleep', 1000 + CHEER_MS, 1000)).toBe('done');
    expect(moodNow('sleep', 1000, 1000 + CHEER_MS)).toBe('sleep');
    // A request or new work wins over the cheer.
    expect(moodNow('ask', 5000, 1000)).toBe('ask');
    expect(moodNow('work', 5000, 1000)).toBe('work');
  });
});

describe('the importer', () => {
  it('knows a Codex-layout sheet: 8 x 9 frames of 192 x 208, at any scale', () => {
    expect(layoutOf(1536, 1872)).toEqual({ kind: 'codex', cols: 8, rows: 9, fw: 192, fh: 208 });
    expect(layoutOf(768, 936)).toMatchObject({ kind: 'codex', fw: 96, fh: 104 });
    expect(rowsFor(layoutOf(1536, 1872))).toEqual([0, 1, 2, 3, 4, 5]);
  });
  it('knows six rows of square frames, and takes anything else as one picture', () => {
    expect(layoutOf(256, 384)).toEqual({ kind: 'rows', cols: 4, rows: 6, fw: 64, fh: 64 });
    expect(layoutOf(300, 200)).toMatchObject({ kind: 'single', cols: 1, rows: 1 });
    expect(rowsFor(layoutOf(300, 200))).toEqual([0, 0, 0, 0, 0, 0]);
  });
  it('counts the frames up to the last that holds anything, at most eight', () => {
    expect(framesInRow([5, 9, 0, 3, 0, 0, 0, 0])).toBe(4);
    expect(framesInRow([0, 0, 0, 0])).toBe(1);
    expect(framesInRow(new Array(12).fill(1))).toBe(8);
  });
  it('scales a frame down to 80 px high and never up', () => {
    expect(keptSize(192, 208)).toEqual({ w: 74, h: 80 });
    expect(keptSize(32, 32)).toEqual({ w: 32, h: 32 });
  });
  it('takes PNG, JPEG, WebP and GIF by their first bytes, and refuses anything else', () => {
    const png = new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0]);
    expect(pictureKind(png)).toBe('png');
    expect(pictureKind(new Uint8Array([0xff, 0xd8, 0xff, 0xe0]))).toBe('jpeg');
    expect(pictureKind(new TextEncoder().encode('RIFF\0\0\0\0WEBPVP8 '))).toBe('webp');
    expect(pictureKind(new TextEncoder().encode('GIF89a'))).toBe('gif');
    expect(refuseFile(1000, new TextEncoder().encode('<svg xmlns="http'))).toBe('kind');
    expect(refuseFile(1000, new TextEncoder().encode('<script>alert(1)'))).toBe('kind');
    expect(refuseFile(0, png)).toBe('empty');
    expect(refuseFile(FILE_MAX + 1, png)).toBe('big');
    expect(refuseFile(1000, png)).toBeNull();
  });
  it('reads nothing of Codex’s or Claude Code’s own: no path in the pets reaches their art or caches, and nothing is fetched', () => {
    const dir = path.resolve(__dirname, '../src/lib/pets');
    for (const f of fs.readdirSync(dir)) {
      const s = fs.readFileSync(path.join(dir, f), 'utf8');
      expect(s, f).not.toMatch(/\bfetch\(|XMLHttpRequest|\.codex\/|\.claude\/|openai\.com|anthropic\.com|buddy/i);
    }
  });
});

describe('a pet she keeps, and one an agent drew', () => {
  const drawn = (): PetFile => ({ format: PET_FORMAT, id: 'fox', name: 'Fox', by: 'agent', palette: { a: '#e8894a', s: '#c96d32', c: '#f7d9c4' }, moods: Object.fromEntries(MOODS.map((m) => [m, builtInGrid('mochi', m)])) as PetFile['moods'] });
  it('a good one passes', () => expect(checkPet(drawn())).toEqual([]));
  it('a grid of the wrong size, a letter it doesn’t know, a missing mood or a colour that isn’t #rrggbb is refused', () => {
    const p = drawn();
    p.moods!.sleep = p.moods!.sleep.slice(1);
    expect(checkPet(p).join()).toMatch(/moods.sleep: must have 10 rows/);
    const q = drawn();
    q.moods!.work[3] = 'aaaa<b>aaaaa';
    expect(checkPet(q).join()).toMatch(/only the letters/);
    const r = drawn();
    delete (r.moods as Record<string, unknown>).fail;
    expect(checkPet(r).join()).toMatch(/moods.fail/);
    const s = drawn();
    s.palette!.a = 'red; background:url(x)';
    expect(checkPet(s).join()).toMatch(/palette.a/);
  });
  it('a sheet must be a PNG data URL of the known shape; drawn and picture at once is refused', () => {
    const sheet = { png: 'data:image/png;base64,iVBORw0KGgo=', frameW: 74, frameH: 80, frames: [1, 2, 3, 4, 5, 6] };
    const ok: PetFile = { format: PET_FORMAT, id: 'mine', name: 'Mine', by: 'person', sheet };
    expect(checkPet(ok)).toEqual([]);
    expect(checkPet({ ...ok, sheet: { ...sheet, png: 'data:image/svg+xml;base64,PHN2Zz4=' } }).join()).toMatch(/PNG/);
    expect(checkPet({ ...ok, sheet: { ...sheet, png: 'javascript:alert(1)' } }).join()).toMatch(/PNG/);
    expect(checkPet({ ...ok, sheet: { ...sheet, frames: [1, 2, 3] } }).join()).toMatch(/frames/);
    expect(checkPet({ ...ok, palette: drawn().palette }).join()).toMatch(/one of the two/);
    expect(checkPet({ ...ok, name: '<img onerror=x>' }).join()).toMatch(/name/);
    expect(checkPet({ ...ok, script: 'x' }).join()).toMatch(/unknown fields: script/);
  });
  it('reads the pet out of an agent’s answer, in a code block or not; its name and id are Lumen’s', () => {
    const r = readDrawn(standInAnswer(), 'Fox', ['fox']);
    expect(r.ok).toBe(true);
    if (r.ok) {
      expect(r.pet).toMatchObject({ id: 'fox-2', name: 'Fox', by: 'agent', format: PET_FORMAT });
      expect(checkPet(r.pet)).toEqual([]);
    }
    const bare = JSON.stringify({ palette: drawn().palette, moods: drawn().moods });
    expect(readDrawn(`Sure! ${bare} Enjoy.`, 'Fox').ok).toBe(true);
  });
  it('refuses an answer with no pet, a bad grid, or anything besides palette and moods', () => {
    expect(readDrawn('I can’t draw that.', 'X')).toMatchObject({ ok: false });
    const extra = JSON.stringify({ palette: drawn().palette, moods: drawn().moods, html: '<script>' });
    const r = readDrawn(extra, 'X');
    expect(r.ok).toBe(false);
    if (!r.ok) expect(r.why.join()).toMatch(/only palette and moods/);
    const short = JSON.stringify({ palette: drawn().palette, moods: { ...drawn().moods, ask: ['aaa'] } });
    expect(readDrawn(short, 'X').ok).toBe(false);
    expect(readDrawn('x'.repeat(30_000), 'X').ok).toBe(false);
  });
  it('gives a new pet an id of its own, never a built-in one', () => {
    expect(petId('Mochi', [])).toBe('mochi-2');
    expect(petId('My Cat!', ['my-cat'])).toBe('my-cat-2');
    expect(petId('', [])).toBe('pet');
  });
});

describe('the settings', () => {
  it('are None, not per agent, moving and on the left until she chooses', () => {
    expect(PREFS_DEFAULT).toEqual({ pet: 'none', perAgent: false, move: true, side: 'left' });
    expect(readPrefs(null)).toEqual(PREFS_DEFAULT);
    expect(readPrefs('not json')).toEqual(PREFS_DEFAULT);
  });
  it('keep what she chose and nothing odd', () => {
    expect(readPrefs(JSON.stringify({ pet: 'byte', perAgent: true, move: false, side: 'right' }))).toEqual({ pet: 'byte', perAgent: true, move: false, side: 'right' });
    expect(readPrefs(JSON.stringify({ pet: '../x', side: 'up', move: 'yes' }))).toEqual(PREFS_DEFAULT);
  });
  it('tints in the agent’s own colour token, an instance as its agent, any other as ag-other', () => {
    expect(agentToken('claude')).toBe('ag-claude');
    expect(agentToken('codex~work')).toBe('ag-codex');
    expect(agentToken('goose')).toBe('ag-other');
    expect(agentToken(undefined)).toBe('ag-other');
    expect(agentInk('cursor').a).toBe('var(--color-ag-cursor)');
    expect(agentInk('cursor').s).not.toMatch(/#|\brgba?\(/);
  });
});
