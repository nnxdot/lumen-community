// Round 28, lane endcard (items 100 B, 118): the one card at a thread's end. The agent's own words on its limit as the
// limit row's quiet line (links kept), the three rows' one anatomy, the card's one place, its theme hook, and its
// motion (none when motion is off).
import { readFileSync } from 'node:fs';
import { describe, expect, it, vi } from 'vitest';
import type { AgentEntry } from '../src/lib/protocol/types';
import { linkParts, quotaWords } from '../src/lib/screens/endcard/quota';
import { CSS_HOOKS } from '../src/lib/theme/format';

const read = (p: string) => readFileSync(new URL(`../src/lib/${p}`, import.meta.url), 'utf8');
const failed = (message: string) => ({ type: 'agent', id: 'e1', agentId: 'devin', at: 0, text: '', state: 'failed', failureKind: 'limit', failure: { message } }) as unknown as AgentEntry;
const DEVIN = 'Your weekly usage quota has been exhausted. Visit https://app.devin.ai/settings/usage to purchase on-demand usage or turn on auto-reload.';

describe("the agent's own words on its limit (118)", () => {
  it('are the words it sent, as it sent them', () => {
    expect(quotaWords(failed(`  ${DEVIN}\n`))).toBe(DEVIN);
    expect(quotaWords(failed('Claude AI usage limit reached'))).toBe('Claude AI usage limit reached');
    expect(quotaWords(undefined)).toBe('');
  });
  it('lose only a JSON wrapper round them', () => {
    const pi = '402: {"message":"This request requires more credits. To increase, visit https://openrouter.ai/settings/credits","code":402}';
    expect(quotaWords(failed(pi))).toBe('This request requires more credits. To increase, visit https://openrouter.ai/settings/credits');
    expect(quotaWords(failed('{"error":{"message":"You exceeded your current quota."}}'))).toBe('You exceeded your current quota.');
    expect(quotaWords(failed('{not json}'))).toBe('{not json}');
  });
  it('keep their links as links, a sentence stop left out', () => {
    expect(linkParts(DEVIN)).toEqual([
      { text: 'Your weekly usage quota has been exhausted. Visit ' },
      { text: 'https://app.devin.ai/settings/usage', url: 'https://app.devin.ai/settings/usage' },
      { text: ' to purchase on-demand usage or turn on auto-reload.' },
    ]);
    expect(linkParts('See https://chatgpt.com/codex/settings/usage.')).toEqual([{ text: 'See ' }, { text: 'https://chatgpt.com/codex/settings/usage', url: 'https://chatgpt.com/codex/settings/usage' }, { text: '.' }]);
    expect(linkParts('no link, javascript:alert(1)')).toEqual([{ text: 'no link, javascript:alert(1)' }]);
  });
});

describe('one card at the thread end (100 B)', () => {
  const rows = { limit: read('screens/cards/LimitLine.svelte'), fresh: read('screens/compose/FreshStrip.svelte') };
  it('each row has the same parts in the same places, and comes and goes the same way', () => {
    for (const [name, src] of Object.entries(rows)) {
      for (const part of ['class="eri', 'class="emk', 'class="etx', 'class="etl', 'class="ekey', 'class="eend']) expect(src, `${name} ${part}`).toContain(part);
      expect(src, name).toMatch(/class="endr[^"]*"[^>]*in:join out:float onoutrostart=\{leaving\}/);
    }
  });
  it('is mounted once, above the message box, and the strips are no longer in the thread', () => {
    const comp = read('screens/Composer.svelte');
    expect(comp).toContain('{#if id && !big && !side}<EndCard {id} />{/if}');
    expect(comp).not.toContain('<FreshStrip');
    const card = read('screens/endcard/EndCard.svelte');
    expect(card.indexOf('<LimitLine')).toBeLessThan(card.indexOf('<FreshStrip'));
    expect(card).not.toContain('<PreviewNote');
    expect(comp).toContain('<PreviewMenu');
    for (const f of ['screens/Conversation.svelte', 'screens/thread/AskTail.svelte']) {
      expect(read(f), f).not.toMatch(/<LimitLine|<PreviewNote/);
    }
  });
  it("a limit reply draws no red block and its log isn't shown (112, 118)", () => {
    const msg = read('screens/AgentMsg.svelte');
    expect(msg).toMatch(/e\.failureKind === 'limit'\}[\s\S]*?class="limpast"[\s\S]*?\{:else if e\.state === 'failed' && e\.failure\}/);
  });
  it('takes colours only from the theme, and has a hook a theme may name', () => {
    const css = read('screens/endcard/endcard.css') + read('screens/cards/limit.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/i);
    expect(CSS_HOOKS).toContain('endc');
    expect(read('screens/endcard/EndCard.svelte')).toContain('class="endc"');
  });
});

describe('its motion', () => {
  it('lifts off and floats away, and is gone at once when motion is off', async () => {
    const root = { dataset: { effects: 'full' } as Record<string, string> };
    vi.stubGlobal('document', { documentElement: root });
    vi.stubGlobal('location', { search: '' });
    vi.stubGlobal('matchMedia', () => ({ matches: false }));
    const { float, join, FLOAT_MS } = await import('../src/lib/screens/endcard/motion');
    const node = { offsetHeight: 40 } as unknown as Element;
    const out = float(node);
    expect(out.duration).toBe(FLOAT_MS);
    // Part way: lifted up and to the right, its place closing; at the end, faded and no height.
    const mid = out.css!(0.6, 0.4);
    expect(mid).toMatch(/translate\((\d+\.\d+)px,-(\d+\.\d+)px\)/);
    expect(out.css!(0, 1)).toMatch(/^height:0\.00px;.*opacity:0\.000;$/);
    expect(out.css!(1, 0)).toContain('height:40.00px');
    expect(join(node).duration).toBeGreaterThan(0);
    root.dataset.effects = 'off';
    expect(float(node).duration).toBe(0);
    expect(join(node).duration).toBe(0);
    root.dataset.effects = 'full';
    vi.stubGlobal('matchMedia', () => ({ matches: true }));
    expect(float(node).duration).toBe(0);
    vi.unstubAllGlobals();
  });
});
