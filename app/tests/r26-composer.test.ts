// Round 26, lane composer (docs/reports/R26-COMPOSER.md). 33: an answer given twice to one request while its computer is
// away is one entry in the outbox, and goes once. 16: an attachment can always be removed before it is sent, on every
// composer key (a thread's, a side chat's, New thread's), while it is still being read and after. 15 and 16: the X's
// rule (the chip's own reach is gone on a phone and the Fold; the X is red only under the pointer, a finger or focus,
// from tokens). 33: the waiting line counts what waits for the thread, and says Offline only while it is away.
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { flushSync } from 'svelte';
import { Outbox, WAITS, type OutEntry } from '../src/lib/offline/outbox.svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { App } from '../src/lib/state/app.svelte';
import { attach, unattach, work } from '../src/lib/state/work.svelte';
import { awayNow, waitingFor } from '../src/lib/offline/reach';
import { WC26 } from '../src/lib/words-r26-composer';
import { markBox } from '../src/lib/pets/clear';
import { pokeMood, pokeOf, BLINK_MS, POKE_MS } from '../src/lib/pets/poke';

const tick = () => new Promise((r) => setTimeout(r, 0));
async function settle(n = 20) {
  for (let i = 0; i < n; i++) await tick();
}
function outbox(reachable: () => boolean) {
  const calls: { method: string; params: Record<string, unknown> }[] = [];
  let text: string | null = null;
  const o = new Outbox({
    call: async (method, params) => (calls.push({ method, params }), {}),
    reachable: () => reachable(),
    read: async () => text,
    write: async (t) => ((text = t), true),
    now: () => Date.now(),
    later: (fn) => {
      const t = setTimeout(fn, 0);
      return () => clearTimeout(t);
    },
  });
  return { o, calls };
}
const allow = (o: Outbox, id: string, what = 'Allow once') => o.put('pending.answer', { id, decision: 'allow', scope: 'once', seen: { type: 'request', id } }, { threadId: 't-1', machineId: 'm-1', what });

describe('an answer that waits (33)', () => {
  it('given twice to one request while away: one entry, and it goes once when the computer is back', async () => {
    let up = false;
    const { o, calls } = outbox(() => up);
    expect(await allow(o, 'p-1')).toBe(WAITS);
    expect(await allow(o, 'p-1')).toBe(WAITS);
    expect(o.entries.filter((e) => e.method === 'pending.answer')).toHaveLength(1);
    up = true;
    o.pump();
    await settle(40);
    expect(calls.filter((c) => c.method === 'pending.answer')).toHaveLength(1);
    expect(o.entries).toEqual([]);
  });

  it('the newest answer takes the first one\'s place while it can still be cancelled, in its place in the order', async () => {
    const { o } = outbox(() => false);
    await o.put('thread.send', { id: 't-1', text: 'before' }, { threadId: 't-1', machineId: 'm-1', text: 'before' });
    await allow(o, 'p-1');
    await o.put('thread.send', { id: 't-1', text: 'after' }, { threadId: 't-1', machineId: 'm-1', text: 'after' });
    await o.put('pending.answer', { id: 'p-1', decision: 'deny' }, { threadId: 't-1', machineId: 'm-1', what: 'Deny' });
    expect(o.entries.map((e) => e.text ?? e.what)).toEqual(['before', 'Deny', 'after']);
    expect(o.entries[1].params.decision).toBe('deny');
  });

  it('once the first may be there already, the second is not kept: the first goes, once', async () => {
    const { o } = outbox(() => false);
    await allow(o, 'p-1');
    const first = o.entries[0];
    // The app stopped while it was being tried: it may be there (outbox.svelte.ts load()).
    (o as unknown as { entries: OutEntry[] }).entries = [{ ...first, maybe: true }];
    expect(await o.put('pending.answer', { id: 'p-1', decision: 'deny' }, { threadId: 't-1', machineId: 'm-1', what: 'Deny' })).toBe(WAITS);
    expect(o.entries).toHaveLength(1);
    expect(o.entries[0].params.decision).toBe('allow');
  });

  it('answers to two requests stay two', async () => {
    const { o } = outbox(() => false);
    await allow(o, 'p-1');
    await allow(o, 'p-2');
    expect(o.entries.map((e) => e.params.id)).toEqual(['p-1', 'p-2']);
  });
});

async function app() {
  const a = new App(new MockEngine(world('demo'), { still: true, speed: 0 }));
  await a.connect();
  flushSync();
  return a;
}
const until = async (f: () => boolean) => {
  for (let i = 0; i < 400 && !f(); i++) await new Promise((r) => setTimeout(r, 2));
};

describe('an attachment before it is sent (16)', () => {
  for (const key of ['t-paged', 'side:t-side', 'new', 'new:draft-1']) {
    it(`can be removed while it is read and after, in the box keyed ${key}`, async () => {
      const a = await app();
      const wk = work(a);
      attach(a, key, [new File(['hello'], 'evokerrkey48.xml', { type: 'text/xml' }), new File([new Uint8Array(400_000)], 'big.bin')]);
      expect(wk.drafts.get(key)).toHaveLength(2);
      // Still being read: removed at once, and its upload stops.
      const reading = wk.drafts.get(key)![1];
      unattach(a, key, reading.key);
      expect(wk.drafts.get(key)!.map((d) => d.name)).toEqual(['evokerrkey48.xml']);
      await until(() => !!wk.drafts.get(key)?.[0]?.attachment);
      expect(wk.drafts.get(key)![0].attachment).toBeTruthy();
      expect(reading.attachment).toBeUndefined();
      // Read, and the agent working or not: removed.
      unattach(a, key, wk.drafts.get(key)![0].key);
      expect(wk.drafts.get(key)).toEqual([]);
      a.dispose();
    });
  }
});

describe('the X on an attachment (15, 16)', () => {
  const css = readFileSync(new URL('../src/lib/screens/compose/r26-box.css', import.meta.url), 'utf8');
  it('the chip itself takes no taps on a phone and the Fold: the X is not covered', () => {
    expect(css).toMatch(/\.ph \.comp \.chip\.atd::after\s*\{\s*content:\s*none;/);
  });
  it('reads as a key that removes only under the pointer, a finger or focus, from the theme\'s tokens', () => {
    const rest = /\.comp \.chip\.atd \.x\.k \{([^}]*)\}/.exec(css)?.[1] ?? '';
    expect(rest).toMatch(/color:\s*var\(--color-m1\)/);
    expect(rest).not.toMatch(/red/);
    for (const state of [':active', ':focus-visible', ':hover']) {
      const r = new RegExp(`\\.comp \\.chip\\.atd \\.x\\.k${state}[^{]*\\{([^}]*)\\}`).exec(css)?.[1] ?? '';
      expect(r, state).toMatch(/background:\s*var\(--color-redbg\)/);
      expect(r, state).toMatch(/color:\s*var\(--color-red\)/);
      expect(r, state).toMatch(/var\(--color-redline\)/);
    }
    // No colour written in: tokens only.
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/i);
  });
});

describe('the thread while its computer is away (33)', () => {
  it('is away only while the phone shows its copy or the thread\'s computer is off; what waits is the thread\'s', async () => {
    const a = await app();
    expect(awayNow(a, 't-paged')).toBeNull();
    expect(waitingFor(a, 't-paged')).toEqual([]);
    // A thread on another computer of the set that is off (the demo's t-tray is on workpc).
    const far = [...a.shells.values()].find((s) => a.machine(s.machineId) && !a.machine(s.machineId)!.self && !a.machine(s.machineId)!.online);
    expect(far?.id).toBe('t-tray');
    expect(awayNow(a, far!.id)).toMatchObject({ kind: 'far', name: a.machine(far!.machineId)!.name });
    a.dispose();
  });
  it('says it in her words', () => {
    expect(WC26.waitFor(1, 'Mac mini')).toBe('1 waits for Mac mini');
    expect(WC26.waitFor(3, 'DESKTOP-G9DMN3G')).toBe('3 wait for DESKTOP-G9DMN3G');
    const t = new Date(2026, 11, 6, 12, 16).getTime();
    expect(WC26.showingAt(t, t + 60_000)).toBe('Showing what you had at 12:16');
    expect(WC26.waitingFor('Mac mini')).toBe('Waiting for Mac mini');
  });
});

describe('the pet\'s mark keeps clear of a card\'s keys (C1)', () => {
  it('judges the mark where it will be once the pet stands at its new place', () => {
    // The pet drawn at (100, 200), its "!" 14 px above and 14 px in; the pet goes to (300, 500).
    const b = markBox({ left: 100, top: 200, width: 24, height: 20 }, { left: 114, top: 186, width: 15, height: 15 }, { left: 300, top: 500, width: 24, height: 20 });
    expect(b).toEqual({ left: 314, top: 486, width: 15, height: 15 });
    // No mark (watching): no box to judge.
    expect(markBox({ left: 0, top: 0, width: 24, height: 20 }, { left: 0, top: 0, width: 0, height: 0 }, { left: 5, top: 5, width: 24, height: 20 }).width).toBe(0);
  });
  it('the pet hides where its mark would cover something, and on a phone and the Fold the "!" stands beside its head', () => {
    const pet = readFileSync(new URL('../src/lib/pets/ComposerPet.svelte', import.meta.url), 'utf8');
    expect(pet).toMatch(/shown = !blocked\(spot, comp, GAP\) && !markBlocked\(me, spot, comp\)/);
    expect(pet).toMatch(/shown = !blocked\(box, comp\) && !markBlocked\(me, box, comp\)/);
    // …with room kept clear round the mark (and a phone's pet), so a key just touching its edge counts.
    expect(pet).toMatch(/blocked\(b, comp, GAP\)/);
    const css = readFileSync(new URL('../src/lib/pets/pets.css', import.meta.url), 'utf8');
    const rule = css.match(/\.cpet\.above\.ask \.cpfx \{([^}]*)\}/)?.[1] ?? '';
    expect(rule).toMatch(/top: 0;/);
    expect(rule).toMatch(/left: -\d+px;/);
  });
});

describe('Antigravity gets its pictures (Sam\'s 14, with lane helpers)', () => {
  it('the box no longer says an agent cannot read pictures', () => {
    expect(readFileSync(new URL('../src/lib/screens/Composer.svelte', import.meta.url), 'utf8')).not.toMatch(/noImages|class="atn"/);
    expect(readFileSync(new URL('../src/lib/words-work.ts', import.meta.url), 'utf8')).not.toMatch(/cannot read pictures/);
  });
});

describe('a tap on a row of the "@" and "/" lists takes it (43)', () => {
  const pop = readFileSync(new URL('../src/lib/screens/ComposerPop.svelte', import.meta.url), 'utf8');
  it('a finger\'s tap is taken when it lifts, its focus change called off, so the field keeps the keyboard', () => {
    expect(pop).toMatch(/ontouchend=\{\(e\) => touchEnd\(e, it\)\}/);
    expect(pop).toMatch(/if \(!was \|\| was\.key !== it\.key \|\| !e\.cancelable\) return;\s*e\.preventDefault\(\);\s*onPick\(it\);/);
  });
  it('a finger that moved (the list scrolled) takes nothing; a mouse still takes the row by its click', () => {
    expect(pop).toMatch(/> 8\) touch = null/);
    expect(pop).toMatch(/onpointerdown=\{\(e\) => e\.preventDefault\(\)\}/);
    expect(pop).toMatch(/onclick=\{\(\) => onPick\(it\)\}/);
  });
});

describe('a click on a pet (49)', () => {
  it('plays each built-in pet\'s own reaction, a hop for the others, with its happy face', () => {
    expect(['mochi', 'byte', 'pip', 'tuft'].map(pokeOf)).toEqual(['squish', 'blink', 'hop', 'wiggle']);
    expect(pokeOf('kept-123')).toBe('hop');
    expect(pokeMood('hop', 0)).toBe('done');
    // Byte blinks: its eyes shut first, then happy.
    expect(pokeMood('blink', 0)).toBe('sleep');
    expect(pokeMood('blink', BLINK_MS)).toBe('done');
    expect(POKE_MS).toBeLessThanOrEqual(1000);
  });
  it('only its body takes the click, only while shown; each reaction moves only with Move on, never under reduced motion', () => {
    const css = readFileSync(new URL('../src/lib/pets/pets.css', import.meta.url), 'utf8');
    expect(css).toMatch(/\.cpet\.shown \.cpb \{\s*pointer-events: auto;/);
    expect(css).toMatch(/\.cpet \{[^}]*pointer-events: none;/);
    for (const p of ['squish', 'blink', 'hop', 'wiggle']) expect(css).toMatch(new RegExp(`\\.cpet\\.mv\\.pk\\[data-poke='${p}'\\] \\.cpb \\{\\s*animation:`));
    expect(css).toMatch(/@media \(prefers-reduced-motion: reduce\) \{\s*\.cpet,\s*\.cpet \* \{\s*animation: none !important;/);
    const pet = readFileSync(new URL('../src/lib/pets/ComposerPet.svelte', import.meta.url), 'utf8');
    // A key under it takes the click (C1's rule); the clear test looks through the pet itself.
    expect(pet).toMatch(/const k = keyAt\(e\.clientX, e\.clientY/);
    const clear = readFileSync(new URL('../src/lib/pets/clear.ts', import.meta.url), 'utf8');
    expect(clear).toMatch(/elementsFromPoint\(x, y\)\.find\(\(e\) => !e\.closest\('\.cpet'\)\)/);
  });
});

describe('one press starts one thread and sends one message (54)', () => {
  it('two fast presses of Start make one thread.create', async () => {
    const a = await app();
    const m = a.engine as MockEngine;
    a.startNew();
    a.newThread!.text = 'Make the relay log rotate';
    const before = m.calls.filter((c) => c.method === 'thread.create').length;
    await Promise.all([a.create(), a.create(), a.create()]);
    expect(m.calls.filter((c) => c.method === 'thread.create').length - before).toBe(1);
    expect(a.creating).toBe(false);
    a.dispose();
  });
  it('the same words pressed twice while on their way make one thread.send; once there, they may go again', async () => {
    const a = await app();
    const m = a.engine as MockEngine;
    const n = () => m.calls.filter((c) => c.method === 'thread.send' && (c.params as { text: string }).text === 'Go on').length;
    await Promise.all([a.send('t-undo', 'Go on'), a.send('t-undo', 'Go on')]);
    expect(n()).toBe(1);
    await a.send('t-undo', 'Go on');
    expect(n()).toBe(2);
    a.dispose();
  });
  it('the box and the side chat\'s questions hold a send on its way; the first open\'s demo key too', () => {
    const comp = readFileSync(new URL('../src/lib/screens/Composer.svelte', import.meta.url), 'utf8');
    expect(comp).toContain('if (pending || sending || composing || promptOffer(app).link || app.guest || (!id && app.creating) || uploading || off) return;');
    expect(comp).toMatch(/if \(sending \|\| composing \|\| app\.guest \|\| \(!id && app\.creating\) \|\| uploading \|\| failedUpload \|\| off\) return;\s*const thread = [^;]+;\s*sending = true;/);
    expect(comp).toContain('const sendDisabled = $derived(!replyBody.trim() || uploading || failedUpload);');
    expect(comp).toMatch(/aria-disabled=\{sendDisabled \|\| !!off \|\| sending \|\| !!pending\}/);
    expect(readFileSync(new URL('../src/lib/screens/side/SideConvo.svelte', import.meta.url), 'utf8')).toMatch(/if \(starting\) return;/);
    expect(readFileSync(new URL('../src/lib/screens/first/try-demo.ts', import.meta.url), 'utf8')).toMatch(/if \(starting\) return;/);
  });
});

describe('on a phone the keyboard\'s Enter is a new line (55)', () => {
  const comp = readFileSync(new URL('../src/lib/screens/Composer.svelte', import.meta.url), 'utf8');
  it('Enter on a phone or the Fold returns before any send, after the "@" and "/" list has had it; Ctrl or ⌘ Enter still sends', () => {
    const pop = comp.indexOf('choose(popItems[popAt]);');
    const nl = comp.indexOf("if (touch && e.key === 'Enter' && !e.ctrlKey && !e.metaKey) return;");
    const big = comp.indexOf("if (big && e.key === 'Enter' && !e.isComposing)");
    const thread = comp.indexOf("if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {\n      e.preventDefault();\n      // r17-steer");
    expect(pop).toBeGreaterThan(0);
    expect(nl).toBeGreaterThan(pop);
    expect(big).toBeGreaterThan(nl);
    expect(thread).toBeGreaterThan(nl);
  });
  it('the keyboard is told Enter is a new line on a phone, and nothing on a computer', () => {
    expect(comp).toMatch(/enterkeyhint=\{touch \? 'enter' : undefined\}/);
  });
});
