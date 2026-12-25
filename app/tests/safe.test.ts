// Round 9, lane safe (Next/docs/reports/R9-SAFE.md): what the app shows must be what it does.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import { W } from '../src/lib/words';

const read = (p: string) => fs.readFileSync(new URL(p, import.meta.url), 'utf8');

describe('an access change while a reply works (AGENTS-11)', () => {
  it('says when it reaches the reply', () => {
    const say = (applies?: 'now' | 'held' | 'next') => W.notice('access-changed', { agent: 'Codex', access: 'Plan', applies });
    expect(say()).toBe('Moved to Plan.');
    expect(say('now')).toBe('Moved to Plan. Codex works at it from now.');
    expect(say('held')).toBe("Moved to Plan. Codex can't switch while it works, so Lumen stops this reply at the first step Plan doesn't allow.");
    expect(say('next')).toBe('Moved to Plan from your next message. This reply goes on as it began.');
  });
  it('says why a held reply stopped, with what it began', () => {
    expect(W.notice('access-held', { agent: 'Codex', access: 'Auto-edit', detail: 'rm -rf build' })).toBe(
      'Lumen stopped Codex at "rm -rf build". Auto-edit doesn\'t allow it.',
    );
    // A long command is one short line: the stopped step shows it whole.
    const long = W.notice('access-held', { agent: 'Codex', access: 'Plan', detail: 'rm -rf build dist .svelte-kit node_modules/.vite && npm run build' });
    expect(long).toBe('Lumen stopped Codex at "rm -rf build dist .svelte-kit node_modu…". Plan doesn\'t allow it.');
    expect(W.notice('access-held', { agent: 'Codex', access: 'Plan' })).toMatch(/began something Plan doesn't allow/);
  });
});

describe('the faults', () => {
  it('Android keeps the permission its one haptic needs', () => {
    const manifest = read('../src-tauri/gen/android/app/src/main/AndroidManifest.xml');
    const vibrates = ['../src/lib/phone/gesture.ts', '../src/lib/context/press.ts'].some((f) => read(f).includes('navigator.vibrate'));
    expect(vibrates).toBe(true);
    expect(manifest).toMatch(/<uses-permission android:name="android\.permission\.VIBRATE" \/>/);
    expect(manifest).not.toMatch(/android\.permission\.VIBRATE"[^>]*tools:node="remove"/);
  });
  it("the beam's size is never a bare Tailwind utility (a bare `ring` drew a 1 px outline round the composer)", () => {
    const beam = read('../src/lib/ui/Beam.svelte');
    const cls = beam.match(/class="bmr ([^"]*)"/)?.[1] ?? '';
    expect(cls.split(/\s+/)).not.toContain('{size}');
    expect(cls).toContain('bm-{size}');
    const css = read('../src/lib/styles/effects.css');
    expect(css).not.toMatch(/\.bmr\.(ring|line)\b/);
  });
  it("a bot's models are named as every other menu names them, and its efforts are the model's own", () => {
    const s = read('../src/lib/bots/BotSettings.svelte');
    // Round 18 (lane shell): Lumen's own menu (ui/Pick.svelte) in place of a <select>; the same names and efforts.
    expect(s).toMatch(/availableModels\.map\(\(m\) => \(\{ value: m\.id, label: plainName\(modelLabel\(m, agent\.models\)\) \}\)\)/);
    // Round 13: the efforts are worked out once (`efforts`). Round 24 (lane botset): agent, model and effort are one
    // row of three menus, so the effort is always the menu (the row of keys is gone), with "Its own effort" first.
    expect(s).toMatch(/const efforts = \$derived\(agent \? effortsOf\(agent, model\) : \[\]\)/);
    expect(s).toMatch(/\[\{ value: '', label: WB24\.ownEffort \}, \.\.\.efforts\.map\(\(ef\) => \(\{ value: ef, label:/);
    expect(s).toMatch(/<Pick id="bot-effort"/);
  });
});
