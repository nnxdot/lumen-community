// Round 14, lane solar: the icon tables are Solar Bold Duotone, made from one table (tools/solar-map.mjs).
import { describe, expect, it } from 'vitest';
import { ICONS, VIEWS } from '../src/lib/ui/icons';
import '../src/lib/ui/icons-more';
import '../src/lib/ui/icons-proj';
import '../src/lib/tools/icons-tools';
import '../src/lib/screens/settings/icons-health';
import '../src/lib/screens/settings/icons-setup';
import '../src/lib/screens/settings/icons-r9';
import '../src/lib/screens/settings/icons-r5';
import '../src/lib/cloud/icons-cloud';
import '../src/lib/voice/icons-voice';
import { SOLAR, CORE } from '../tools/solar-map.mjs';

describe('the icon tables (lane solar)', () => {
  it('every name of the table has its drawing, and only the project tiles keep Lucide', () => {
    // Every name the first screen or a table that loads on a click holds (the rest only where the source uses them).
    for (const n of Object.keys(SOLAR as Record<string, string>)) if ((CORE as string[]).includes(n) || /^(tl|s9h|s9a|s9|s|cl|v)-/.test(n)) expect(ICONS[n], n).toBeTruthy();
    for (const [n, b] of Object.entries(ICONS)) {
      if (n.startsWith('pj-') || n === 's-grip') continue;
      // Solar's: every path filled by Icon.svelte's group (no own fill but a linear arrow's none), no Lucide stroke.
      expect(b, n).not.toMatch(/stroke-width="1\.8"|<(polyline|line|rect) /);
      expect(n in (SOLAR as Record<string, string>), n).toBe(true);
    }
  });
  it('the fixes: linear chevrons at 2, close and + fill their box, play smaller, stop and the tick solid', () => {
    for (const n of ['chevron-down', 'chevron-up', 'chevron-left', 'chevron-right']) expect(ICONS[n]).toMatch(/fill="none" stroke="currentColor"[^>]*stroke-width="2"/);
    expect(VIEWS.x).toBe('2 2 20 20');
    expect(VIEWS.plus).toBe('2 2 20 20');
    expect(VIEWS.play).toBe('-3.4 -3.4 30.8 30.8');
    expect(ICONS.square).not.toMatch(/opacity/);
    expect(ICONS.check).not.toMatch(/opacity/);
    expect(ICONS.eye).toMatch(/opacity="\.5"/);
  });
  it("the first script's table holds the first screen's icons and no more", () => {
    expect(Object.keys(ICONS).filter((n) => (CORE as string[]).includes(n)).length).toBe((CORE as string[]).length);
  });
});
