// Round 27, lane settings: the cloud providers' own marks (62), a held Settings row (82), the long thread's line (89).
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { PIXEL } from '../src/lib/cloud/marks-pixel';
import { cloud, providerOf } from '../src/lib/cloud/cloud.svelte';
import { WT9 } from '../src/lib/screens/compose/words-turn';

const ROOT = join(__dirname, '..');
const read = (p: string) => readFileSync(join(ROOT, p), 'utf8');
const PROVIDERS = ['hetzner', 'digitalocean', 'azure'] as const;
const COLOUR = /#[0-9a-f]{3,8}\b|\brgba?\(|\bhsla?\(|(?<![-\w])(white|black|red|blue|grey|gray)(?![-\w])/i;

describe('62: each cloud provider has its own mark', () => {
  it('ships a mark file for each provider, a plain picture with no script or link', () => {
    for (const p of PROVIDERS) {
      const svg = read(`static/clouds/${p}.svg`);
      expect(svg.startsWith('<svg')).toBe(true);
      expect(svg).not.toMatch(/<script|href=|on[a-z]+=/i);
    }
    const notice = read('static/clouds/NOTICE');
    for (const p of PROVIDERS) expect(notice).toContain(`${p}.svg`);
  });
  it('has a 9 by 9 pixel mark for each provider under pixel icons', () => {
    for (const p of PROVIDERS) {
      expect(PIXEL[p]).toMatch(/^M\d/);
      for (const n of PIXEL[p].match(/\d+/g)!.map(Number)) expect(n).toBeLessThanOrEqual(9);
    }
  });
  it('no letters on tiles are left in Cloud', () => {
    for (const f of ['src/lib/cloud/CloudPart.svelte', 'src/lib/cloud/CloudSheet.svelte']) expect(read(f)).not.toMatch(/hetzner: 'H'|digitalocean: 'DO'|azure: 'Az'/);
  });
  it('knows a cloud computer by its member or its machine', () => {
    cloud.s = { servers: [{ id: 'x1', provider: 'azure', member: 's_1', machineId: 'm_1' }, { id: 'x2', provider: 'hetzner', member: 's_2' }] } as never;
    expect(providerOf('s_1')).toBe('azure');
    expect(providerOf('m_1')).toBe('azure');
    expect(providerOf('s_2')).toBe('hetzner');
    expect(providerOf('m_9')).toBeUndefined();
    expect(providerOf(undefined)).toBeUndefined();
    cloud.s = null;
  });
});

describe('82, 89: colours only from the theme', () => {
  it('the new stylesheets and the mark name no colour of their own', () => {
    const css = [read('src/lib/screens/settings/press-r27.css'), read('src/lib/screens/compose/fresh-r27.css'), read('src/lib/cloud/CloudMark.svelte').split('<style>')[1]];
    for (const c of css) expect(c.replace(/\/\*[\s\S]*?\*\//g, '')).not.toMatch(COLOUR);
  });
  it('a held Settings row does not scale and fills from the tokens', () => {
    const c = read('src/lib/screens/settings/press-r27.css');
    expect(c).toMatch(/transform: none/);
    expect(c).toMatch(/var\(--color-sel\)/);
    expect(c).toMatch(/var\(--color-hov\)/);
    expect(c).toMatch(/border-top-left-radius: inherit/);
  });
});

describe("89: the long thread's line", () => {
  it('speaks in whole short words', () => {
    expect(WT9.longLine).toMatch(/thread.*long/i);
    expect(WT9.freshLine).toMatch(/recap.*edit/);
    expect(WT9.inProject('Certael')).toBe('In Certael');
    for (const w of [WT9.startFresh, WT9.withoutRecap, WT9.alwaysRecapShort, WT9.neverAskShort, WT9.askEach]) expect(w).not.toMatch(/[—–]/);
  });
});
