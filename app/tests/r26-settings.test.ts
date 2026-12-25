// Round 26, lane settings (docs/reports/R26-SETTINGS.md): Sam's 17 (an agent's program as its path), 18 (the sign-in
// box), 27 (the agents list's columns), 29 (the "+" of Your picture, a picture's effect) and 40 and 41 (Cloud and New
// cloud server): the pure parts, what the mock engine does with a server's name, and the files' own rules.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { splitPath } from '../src/lib/agents-there/program-path';
import { goodName, nearest, suggestName, whereFrom } from '../src/lib/cloud/near';
import { CLOUD_METHODS } from '../src/lib/protocol/schema-cloud';
import type * as P from '../src/lib/protocol/types';

const SRC = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../src/lib');
const read = (f: string) => fs.readFileSync(path.join(SRC, f), 'utf8');

describe("Sam's 17: an agent's program as its path", () => {
  it('keeps the last folder and the program whole, the rest gives way', () => {
    expect(splitPath('~/.local/share/devin/cli/_versions/current/bin/devin')).toEqual({ head: '~/.local/share/devin/cli/_versions/current', tail: '/bin/devin' });
    expect(splitPath('~/.local/bin/claude')).toEqual({ head: '~/.local', tail: '/bin/claude' });
    expect(splitPath('/opt/claude')).toEqual({ head: '', tail: '/opt/claude' });
    expect(splitPath('claude')).toEqual({ head: '', tail: 'claude' });
    expect(splitPath('~\\AppData\\Roaming\\npm\\codex.cmd')).toEqual({ head: '~\\AppData\\Roaming', tail: '\\npm\\codex.cmd' });
    expect(splitPath('')).toEqual({ head: '', tail: '' });
  });
  it('the row reads the path the engine sends, never "Where Lumen found it"', () => {
    const page = read('agents-there/AgentPage.svelte');
    const row = read('agents-there/ProgramRow.svelte');
    expect(page).toMatch(/<ProgramRow agent=\{a\}/);
    expect(read('agents-there/words-agentsview.ts')).not.toMatch(/Where Lumen found it/);
    expect(row).toMatch(/'agent\.plan'/);
    expect(row).toMatch(/p\.chosen \?\? p\.foundAt/);
    expect(row).toMatch(/WR26S\.copyPath/);
    expect(row).toMatch(/WR26S\.noneFound/);
  });
});

describe("Sam's 18: the sign-in box", () => {
  const css = read('screens/settings/setup-r26.css');
  const flow = read('screens/settings/AgentFlow.svelte');
  it('on a Settings page the keys sit on the page’s ground, with no band under them', () => {
    expect(css).toMatch(/\.spage\.agflow \.afkeys \{[^}]*background: var\(--color-g\)/);
    expect(css).toMatch(/\.spage\.agflow \.afkeys::after \{[^}]*content: none/);
  });
  it('an agent that signs in its own way says what to do, offers its command and Check again, the main key last', () => {
    const part = flow.slice(flow.indexOf("{:else if kind === 'signIn'}"), flow.lastIndexOf('{:else}'));
    expect(part).toMatch(/note \|\| WR26S\.signInSteps/);
    expect(part).toMatch(/agent\.signIn/);
    const keys = part.slice(part.indexOf('afkeys'));
    expect(keys.indexOf('WA.close')).toBeLessThan(keys.indexOf('WR26S.checkAgain'));
    expect(keys.lastIndexOf('btn pri')).toBeGreaterThan(keys.indexOf('WA.website'));
    // No empty info box any more: the words are text.
    expect(flow).not.toMatch(/afend info/);
  });
});

describe("Sam's 27: the agents list's columns", () => {
  it('the bar is the lowest of the limits', () => {
    const left = read('screens/settings/AgentLeft.svelte');
    expect(left).toMatch(/tightest\(/);
    expect(read('agents-there/AgentLine.svelte')).toMatch(/<AgentLeft agentId=\{a\.id\} bar lowest \/>/);
  });
  it('a long version fits its column, cut with its whole in the tip, never pushing the others', () => {
    const css = read('agents-there/agentsview-r26.css');
    expect(css).toMatch(/\.avlist \.avl-ver \.avl-vn \{[^}]*max-width: 100%/);
    expect(read('agents-there/AgentLine.svelte')).toMatch(/a\.version\.length > 14 \? a\.version/);
  });
});

describe("Sam's 29: Your picture and a picture's effect", () => {
  const sec = read('dots/BackgroundSection.svelte');
  it('an undrawn tile is never `.empty`, the lists’ empty page that padded the plus down', () => {
    expect(sec).not.toMatch(/class:empty=/);
    expect(sec).toMatch(/class:bgnil=/);
  });
  it('offers every scene’s treatment for a picture: the see-through wash first, then the dots', () => {
    expect(sec).toMatch(/const EFFECTS: readonly Style\[\] = \['translucent', 'lake', 'dunes', 'glow', 'tide'\]/);
    expect(sec).toMatch(/bind:this=\{fx\[y\]\}/);
  });
  it('a picture picked from dots or none starts see-through; one kept from before is read as it was', () => {
    expect(sec).toMatch(/isPicture\(s\) && !isPicture\(p\.scene\) && p\.style === 'lake' \? \{ scene: s, style: 'translucent' \}/);
    // The kept record is unchanged: prefs.ts still reads a saved Lake in dots as dots.
    expect(read('dots/prefs.ts')).toMatch(/export const STYLES = \['lake', 'dunes', 'glow', 'tide', 'translucent'\] as const;/);
  });
});

describe("Sam's 41: the nearest place, a server's name", () => {
  const dO: P.CloudPlace[] = ['ams3', 'blr1', 'fra1', 'lon1', 'nyc1', 'sfo3', 'sgp1', 'syd1', 'tor1'].map((id) => ({ id, name: id }));
  it('finds where this computer is from its time zone', () => {
    expect(whereFrom('Europe/London', 0)).toEqual([51.51, -0.13]);
    expect(whereFrom('Europe/Lisbon', 0)).toEqual([50, 0]);
    expect(whereFrom('Etc/UTC', 0)).toBeNull();
  });
  it('marks the nearest of a provider’s places, and none it can’t place', () => {
    expect(nearest(dO, whereFrom('Europe/London', 0))).toBe('lon1');
    expect(nearest(dO, whereFrom('Europe/Amsterdam', 60))).toBe('ams3');
    expect(nearest(dO, whereFrom('America/Los_Angeles', -480))).toBe('sfo3');
    expect(nearest(dO, whereFrom('Asia/Kolkata', 330))).toBe('blr1');
    expect(nearest(dO, whereFrom('Australia/Sydney', 600))).toBe('syd1');
    expect(nearest([{ id: 'mars1', name: 'Mars' }], whereFrom('Europe/London', 0))).toBeNull();
    expect(nearest(dO, null)).toBeNull();
  });
  it('suggests a name after the ones she has, and takes only names every provider takes', () => {
    expect(suggestName('ams3', [])).toBe('lumen-ams-1');
    expect(suggestName('ams3', ['lumen-ams-1', 'lumen-ams-2'])).toBe('lumen-ams-3');
    expect(suggestName('westeurope', [])).toBe('lumen-westeurope-1');
    expect(goodName('lumen-ams-1')).toBe(true);
    for (const bad of ['', 'Lumen', '1box', 'box-', 'my box', 'a'.repeat(41)]) expect(goodName(bad)).toBe(false);
  });
  it('the check of cloud.create takes the name', () => {
    const errs = (v: unknown) => {
      const c = { errors: [] as string[], strict: true };
      CLOUD_METHODS['cloud.create']!.params(v, '$', c);
      return c.errors;
    };
    expect(errs({ provider: 'hetzner', size: 'cx33', place: 'fsn1' })).toEqual([]);
    expect(errs({ provider: 'hetzner', size: 'cx33', place: 'fsn1', name: 'lumen-fsn-1' })).toEqual([]);
  });
  it('the mock engine makes it with her name, and refuses a bad or taken one', async () => {
    const { MockEngine } = await import('../src/lib/engine/mock/MockEngine');
    const { world } = await import('../src/lib/engine/mock/sets');
    const { App } = await import('../src/lib/state/app.svelte');
    const eng = new MockEngine(world('demo'), { still: true, speed: 0 });
    await new App(eng).connect();
    await eng.cloudSeed('hetzner');
    const r = (await eng.call('cloud.create', { provider: 'hetzner', size: 'cx33', place: 'fsn1', name: 'lumen-fsn-1' })) as { server: P.CloudServer };
    expect(r.server.name).toBe('lumen-fsn-1');
    await expect(eng.call('cloud.create', { provider: 'hetzner', size: 'cx33', place: 'fsn1', name: 'lumen-fsn-1' })).rejects.toThrow(/yours already/);
    await expect(eng.call('cloud.create', { provider: 'hetzner', size: 'cx33', place: 'fsn1', name: 'Bad Name' })).rejects.toThrow(/lowercase/);
    const plain = (await eng.call('cloud.create', { provider: 'hetzner', size: 'cx33', place: 'fsn1' })) as { server: P.CloudServer };
    expect(plain.server.name).toMatch(/^lumen-[a-z0-9]+$/);
  }, 20_000);
});

describe('Cloud (Sam’s 40): every action of before keeps a place', () => {
  const part = read('cloud/CloudPart.svelte');
  it('the providers are cards, each with its state and its key', () => {
    expect(part).toMatch(/class="card cl26pc cltrow"/);
    expect(part).toMatch(/provState\(p\)/);
    for (const w of ['WD23.addToken', 'WD23.removeToken', 'WD23.newToken', 'WD23.signInMs', 'WD23.signOut']) expect(part).toContain(w);
  });
  it('a server row keeps its steps, Try again, Delete, power, Restart, Forget and Set up Lumen…', () => {
    for (const w of ['stepsOf = x.id', "kind: 'retry'", "kind: 'delete'", 'power(x)', 'askRestart(x)', "'cloud.forget'", 'mineOf = m', 'WR26S.open', 'WR26S.stop', 'WR26S.start']) expect(part).toContain(w);
  });
  it('the foot note with its shield stays', () => {
    expect(part).toMatch(/<Icon name="shield-check" size=\{16\} \/><span>\{WR26S\.foot\}/);
  });
});

describe('Helpers start at (lane helpers): the row, the mock, the search', () => {
  it('the mock engine keeps the level, and "" takes it back to absent', async () => {
    const { MockEngine } = await import('../src/lib/engine/mock/MockEngine');
    const { world } = await import('../src/lib/engine/mock/sets');
    const { App } = await import('../src/lib/state/app.svelte');
    const eng = new MockEngine(world('demo'), { still: true, speed: 0 });
    await new App(eng).connect();
    let r = (await eng.call('settings.set', { helperAccess: 'auto' })) as { settings: P.Settings };
    expect(r.settings.helperAccess).toBe('auto');
    r = (await eng.call('settings.set', { helperAccess: 'fullAccess' })) as { settings: P.Settings };
    expect(r.settings.helperAccess).toBe('fullAccess');
    r = (await eng.call('settings.set', { helperAccess: '' })) as { settings: P.Settings };
    expect('helperAccess' in r.settings).toBe(false);
  });
  it('the check of settings.set takes "" and the four levels, nothing else', async () => {
    const { METHODS } = await import('../src/lib/protocol/schema');
    const errs = (v: unknown) => {
      const c = { errors: [] as string[], strict: true };
      METHODS['settings.set'].params(v, '$', c);
      return c.errors;
    };
    for (const a of ['', 'plan', 'acceptEdits', 'auto', 'fullAccess']) expect(errs({ helperAccess: a })).toEqual([]);
    expect(errs({ helperAccess: 'everything' })).not.toEqual([]);
  });
  it('Conversations places subagents after main access, keeps the automatic option first and is searchable', async () => {
    const t = read('screens/settings/Threads.svelte');
    expect(t).toContain('label="Main thread"');
    expect(t.indexOf('label="Main thread"')).toBeLessThan(t.indexOf('label="Subagents"'));
    expect(t).toContain("[{ id: '', label: WR26S.asAgentAsks, sub: WR26S.asAgentAsksSub }, ...accessOptions]");
    expect(t).toContain('setSettings(app, { helperAccess:');
    expect(t).toContain("if (id === 'fullAccess' && !local) return;");
    const { FIND } = await import('../src/lib/words-settings');
    const row = FIND.conversations.find((x) => x[0] === 'Subagents');
    expect(row?.[1]).toMatch(/sub-agent/);
  });
});

describe('C4: the phone’s Settings names the device it is on', () => {
  it('a computer, a phone, and the open Fold’s layout by the user agent', async () => {
    const { deviceKind } = await import('../src/lib/screens/settings/device-kind');
    const { WR26S } = await import('../src/lib/words-r26-settings');
    const pixel = 'Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Mobile Safari/537.36';
    const tab = 'Mozilla/5.0 (Linux; Android 14; SM-X710) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36';
    expect(deviceKind('computer', pixel)).toBe('computer');
    expect(deviceKind('phone', tab)).toBe('phone');
    expect(deviceKind('fold', pixel)).toBe('phone');
    expect(deviceKind('fold', tab)).toBe('tablet');
    expect(WR26S.hereGroup('phone')).toBe('This phone and yours');
    expect(WR26S.hereGroup('tablet')).toBe('This tablet and yours');
    expect(WR26S.hereGroup('computer')).toBe('This computer and yours');
    expect(read('phone/PSettings.svelte')).toMatch(/WR26S\.hereGroup\(deviceKind\(app\.layout\)\)/);
  });
});

describe('C8: the app’s own name, from one place', () => {
  it('Lumen on a Mac, Android and iOS; Lumen Next on Windows and Linux', async () => {
    const { nameOn, osOf } = await import('../src/lib/app-name.svelte');
    expect(nameOn('mac')).toBe('Lumen');
    expect(nameOn('android')).toBe('Lumen');
    expect(nameOn('ios')).toBe('Lumen');
    expect(nameOn('windows')).toBe('Lumen Next');
    expect(nameOn('linux')).toBe('Lumen Next');
    expect(osOf('Mozilla/5.0 (Linux; Android 15; Pixel 9) Mobile')).toBe('android');
    expect(osOf('Mozilla/5.0 (X11; Linux x86_64)')).toBe('linux');
    expect(osOf('Mozilla/5.0 (Windows NT 10.0; Win64; x64)')).toBe('windows');
    expect(osOf('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)')).toBe('mac');
  });
  it('the words follow the name the shell gives', async () => {
    const { appNameFrom } = await import('../src/lib/app-name.svelte');
    const { WP } = await import('../src/lib/words-phone');
    appNameFrom('windows');
    expect(WP.reachOff).toBe('Only this computer can reach Lumen Next now.');
    appNameFrom('android');
    expect(WP.connectText).toMatch(/^Lumen on this phone steers/);
    appNameFrom('mac');
  });
  it('no words file says "Lumen Next" in a sentence', () => {
    const files: string[] = [];
    const walk = (d: string) => {
      for (const e of fs.readdirSync(d, { withFileTypes: true })) {
        const f = path.join(d, e.name);
        if (e.isDirectory()) walk(f);
        else if (/^words.*\.ts$/.test(e.name)) files.push(f);
      }
    };
    walk(SRC);
    const said = files.flatMap((f) => fs.readFileSync(f, 'utf8').split('\n').filter((l) => /Lumen Next/.test(l) && !/^\s*(\/\/|\*|\/\*)/.test(l)).map((l) => `${path.relative(SRC, f)}: ${l.trim()}`));
    expect(said).toEqual([]);
  });
});

describe("Sam's 45: GitHub's sign-in from a phone", () => {
  it('Open GitHub copies the code and opens the page in the same press', () => {
    const acc = read('screens/settings/Account.svelte');
    const key = acc.slice(acc.indexOf('class="btn pri k acopen"'));
    expect(key.slice(0, 200)).toMatch(/void copy\(s\.signingIn!\.userCode\); openLink\(s\.signingIn!\.verifyAt\);/);
  });
});

describe("Sam's 53: Which computers fits on a phone", () => {
  it('on a phone and the Fold the key is as wide as its words, up to the rest of the row, never 200 px fixed', () => {
    const css = read('tools/reach-part.css');
    const phone = css.slice(css.indexOf("Round 26 (Sam's 53"));
    expect(phone).toMatch(/\.ph \.sett \.rpart \.rprow:not\(button\) \{\s*grid-template-columns: minmax\(96px, 1fr\) minmax\(0, max-content\);/);
    expect(phone).toMatch(/:root \.ph \.rpart \.rpk\.rpw \{[^}]*width: auto;[^}]*min-width: 0;[^}]*max-width: 100%;/);
  });
});

describe('round 26 settings: colours only from the theme’s tokens', () => {
  const FILES = ['agents-there/agentsview-r26.css', 'agents-there/AgentLine.svelte', 'agents-there/ProgramRow.svelte', 'screens/settings/setup-r26.css', 'screens/settings/AgentFlow.svelte', 'screens/SignIn.svelte', 'dots/BackgroundSection.svelte', 'cloud/cloud-r26.css', 'cloud/CloudPart.svelte', 'cloud/CloudSheet.svelte'];
  it.each(FILES)('%s writes no colour in', (f) => {
    const t = read(f).replace(/\/\*[\s\S]*?\*\//g, '').replace(/<!--[\s\S]*?-->/g, '');
    expect(t).not.toMatch(/#[0-9a-fA-F]{3,8}\b(?![\w-])/);
    expect(t).not.toMatch(/\b(rgb|rgba|hsl|hsla)\(/);
    expect(t).not.toMatch(/:\s*(white|black|red|green|blue|gray|grey)\s*;/);
  });
});
