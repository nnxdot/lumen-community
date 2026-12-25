// Round 28, lane small (docs/reports/R28-SMALL.md): Sam's 101 and 109 (the message boxes' empty band), 104 (Your list:
// Inbox, Threads or Both) and 116 (no "Nothing needs you" in the Inbox).
import { afterEach, beforeEach, describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { App } from '../src/lib/state/app.svelte';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { placeKey, placeNow, placeOfKey, placesOf } from '../src/lib/places/places';
import { FIND } from '../src/lib/words-settings';

const LIB = path.resolve(__dirname, '../src/lib');
const read = (f: string) => fs.readFileSync(path.join(LIB, f), 'utf8');

// A storage of this test's own (node has none, or one that warns).
const kept = new Map<string, string>();
beforeEach(() => {
  kept.clear();
  (globalThis as { localStorage?: unknown }).localStorage = {
    getItem: (k: string) => kept.get(k) ?? null,
    setItem: (k: string, v: string) => void kept.set(k, String(v)),
    removeItem: (k: string) => void kept.delete(k),
  };
});


async function app() {
  const a = new App(new MockEngine(world('demo'), { still: true }));
  await a.connect();
  return a;
}

describe('Build 39 Inbox', () => {
  it('ignores a legacy list choice and retires the second shortcut', async () => {
    kept.set('lumen.yourList', 'threads');
    const a = await app();
    expect(placesOf(a).map(p => p.id)).not.toContain('threads');
    expect(placeKey('inbox')).toBe('1');
    expect(placeOfKey('2')).toBeNull();
    a.setNav('threads');
    expect(placeNow(a)).toBe('inbox');
    expect(a.nav).toBe('inbox');
    expect(a.inboxScope).toBe('All');
    expect(FIND.threads.some(row=>row[0]==='Your list')).toBe(false);
  });
});

describe('101 and 109: the message boxes keep the dictation key its own size', () => {
  // The cause: the dictation key's group and a visual card's diagram share the class `.vdg`; the diagram's sheet
  // gives it at least 120 px, which stood the text row 120 px tall round the words.
  it('the diagram has its own class now (.vdgm), so its 120 px rule no longer reaches the dictation key', () => {
    expect(read('voice/DictateKey.svelte')).toMatch(/class="vdg \{size\}"/);
    expect(read('markdown/visual-card.css')).toMatch(/\.vdgm \{[^}]*min-height: 120px/);
    expect(read('markdown/visual-card.css')).not.toMatch(/^\.vdg[ .:{]/m);
    expect(read('markdown/Diagram.svelte')).toMatch(/class="vdgm"/);
  });
  for (const [f, sel] of [
    ['screens/compose/r26-box.css', '.comp .vdg.pc'],
    ['bots/bots.css', '.botcomp .vdg.pc'],
  ] as const) {
    it(`${f}: ${sel} takes the diagram's height, corners and clip back`, () => {
      const s = read(f);
      const at = s.indexOf(`${sel} {`);
      expect(at).toBeGreaterThan(-1);
      const rule = s.slice(at, s.indexOf('}', at));
      expect(rule).toMatch(/min-height: 0/);
      expect(rule).toMatch(/overflow: visible/);
      expect(rule).toMatch(/border-radius: 0/);
    });
  }
  it('the bot box asks for one line and grows with the words', () => {
    expect(read('bots/BotComposer.svelte')).toMatch(/<textarea[^>]*rows="1"/);
    expect(read('bots/BotComposer.svelte')).toMatch(/ta\.style\.height = `\$\{ta\.scrollHeight\}px`/);
  });
});

describe('116: the Inbox says nothing when nothing needs her', () => {
  for (const f of ['screens/ListColumn.svelte', 'phone/PList.svelte'])
    it(`${f} draws no "Nothing needs you" line`, () => {
      expect(read(f)).not.toMatch(/W\.nothingNeedsYou/);
      expect(read(f)).not.toMatch(/class="clear"/);
    });
});

// ---------- Second task ----------
describe('122: every fold arrow in the lists at the head\'s right end, one way', () => {
  it('Done (groups.css) puts its chevron at its right end, no longer first', () => {
    const css = read('inbox/groups.css').replace(/\/\*[\s\S]*?\*\//g, '');
    expect(css).not.toMatch(/\.gh\.fold\.r26g > \.fch \{[^}]*order: -1/);
    expect(css).toMatch(/\.gh\.fold\.r26g > \.fch \{[^}]*margin-left: auto/);
    expect(css).not.toMatch(/\.gh\.fold\.r26g \{[^}]*width: fit-content/);
    expect(read('inbox/GroupHead.svelte')).toMatch(/<span class="gn">\{n0\(n\)\}<\/span><Icon name="chevron-down"[^>]*class="fch"/);
  });
  it('the Group key\'s heads keep theirs at the right end', () => {
    expect(read('inbox/GroupFold.svelte')).toMatch(/<span class="r27sp"><\/span><Icon name="chevron-down"[^>]*class="fch"/);
  });
  it('a project\'s folder and Archived (FoldHead) put theirs last too, after the hairline', () => {
    const s = read('screens/FoldHead.svelte');
    expect(s.indexOf('class="fch fend"')).toBeGreaterThan(s.indexOf('class="gn"'));
    expect(read('screens/fold-head-r28.css')).toMatch(/\.gh\.fold > \.fch\.fend \{[^}]*order: 1;[^}]*margin-left: auto/);
  });
  it('one direction: down when open, turned to point right when folded', () => {
    expect(read('styles/r9-inbox.css')).toMatch(/\.gh\.fold\.shut \.fch \{\s*transform: rotate\(-90deg\)/);
  });
});

describe('123: Replied (the agent ended its turn) and Done (she put the thread away)', () => {
  it('the state word, the subline and the empty lists say Replied', async () => {
    const { STATE_WORDS, W } = await import('../src/lib/words');
    expect(STATE_WORDS.finished).toBe('Replied');
    expect(STATE_WORDS.done).toBe('Done');
    expect(W.emptyChanged[1]).not.toMatch(/inish/);
    expect(W.emptyReview[1]).not.toMatch(/inish/);
  });
  it('the agents\' tools, bots, notifications, archiving and the shell\'s notices', async () => {
    const { WRC } = await import('../src/lib/tools/words-reach-computers');
    expect(WRC.run.finished).toBe('Replied');
    expect(read('../../src-tauri/src/words.rs')).toMatch(/AlertKind::Finished => format!\("\{agent\} replied"\)/);
    expect(read('screens/settings/words-r23s-shell.ts')).toMatch(/archiveLabel: 'Archive done threads'/);
    expect(read('words-filing.ts')).toMatch(/whenDone: 'When it moves to Done'/);
    expect(read('words-notify.ts')).toMatch(/An agent replies with changes to review/);
    expect(read('words-reach.ts')).toMatch(/asks you something, replies or fails/);
    expect(read('bots/words-bots.ts')).toMatch(/return `\$\{t\} replied\.`/);
    expect(read('bots/words-bots.ts')).toMatch(/'When one replies'/);
    expect(read('bots/words-botsui.ts')).toMatch(/finished: 'replied'/);
    expect(read('addons-manage/words.ts')).toMatch(/'turn\.finished': 'an agent replies'/);
  });
});
