// Round 23 settings, lane devices (docs/reports/R23S-DEVICES.md): the redrawn Devices, Account and Cloud panes.
//   - every file the lane added or changed takes its colours from the theme's tokens;
//   - GitHub moved from Devices to Account, and "Pushes with the app closed" left Devices (lane alerts shows it in
//     Notifications);
//   - the pairing card's stand-in is drawn, never a code: it makes no QR and the real code is only made on a press;
//   - Cloud's provider rows each have a key, and the power switch asks before switching off.
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { WD23 } from '../src/lib/devices/words-r23s-devices';

const LIB = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../src/lib');
const read = (f: string) => fs.readFileSync(path.join(LIB, f), 'utf8');
const FILES = [
  'devices/RelayRoute.svelte',
  'devices/PairCard.svelte',
  'devices/DeviceCards.svelte',
  'devices/r23s-devices.css',
  'devices/words-r23s-devices.ts',
  'screens/settings/DevicesPart.svelte',
  'screens/settings/Account.svelte',
  'screens/settings/account-r23s.css',
  'cloud/CloudPart.svelte',
  'cloud/r23s-cloud.css',
];
const NAMED = /\b(?:color|background|border(?:-[a-z]+)?|fill|stroke|outline)\s*:\s*[^;]*\b(?:white|black|red|green|blue|gray|grey|orange|yellow|purple|pink|silver|navy|teal)\b/i;
function literals(text: string): string[] {
  const out: string[] = [];
  for (const [i, line] of text.split('\n').entries()) {
    const code = line.replace(/\/\/.*$/, '').replace(/\/\*.*?\*\//g, '').replace(/var\(--[\w-]+[^)]*\)/g, 'var()');
    if (/[:=(\s]#[0-9a-fA-F]{3,8}\b(?![\w-])/.test(code)) out.push(`${i + 1}: ${line.trim()}`);
    else if (/\b(?:rgba?|hsla?|oklch|lab|lch)\(/i.test(code)) out.push(`${i + 1}: ${line.trim()}`);
    else if (NAMED.test(code)) out.push(`${i + 1}: ${line.trim()}`);
  }
  return out;
}

describe('round 23 devices: colours from the theme', () => {
  for (const f of FILES)
    it(f, () => {
      expect(literals(read(f))).toEqual([]);
    });
  it('the scan finds a literal when there is one', () => {
    expect(literals('.x { color: #fff; }\n.y { background: rgb(0 0 0); }\n.z { border-color: red; }')).toHaveLength(3);
  });
  it('corners come from the radius tokens', () => {
    for (const f of FILES.filter((x) => x.endsWith('.css'))) expect(read(f).match(/border-radius:\s*\d+px/g) ?? [], f).toEqual([]);
  });
});

describe('round 23 devices: what moved', () => {
  const devices = read('screens/settings/DevicesPart.svelte');
  const account = read('screens/settings/Account.svelte');
  it('GitHub is in Account, not Devices', () => {
    expect(devices).not.toMatch(/GitHubRow\.(c|get)/);
    expect(account).toMatch(/GitHubRow\.c/);
    expect(account).toMatch(/WD23\.githubHead/);
  });
  it('pushes with the app closed left Devices', () => {
    expect(devices).not.toMatch(/PushDevices\.svelte|<PushDevices/);
  });
  it('Rename and Keep awake are on this computer’s card', () => {
    expect(devices).toMatch(/machineName: t/);
    expect(devices).toMatch(/keepAwake: st\.keepAwake === false/);
  });
});

describe('round 23 devices: the pairing card', () => {
  const pair = read('devices/PairCard.svelte');
  it('the stand-in is drawn here and makes no code', () => {
    expect(pair).not.toMatch(/qrcode/);
    expect(pair).toMatch(/STANDIN/);
  });
  it('the real code is loaded and made only once the engine has one', () => {
    expect(pair).toMatch(/if \(pairing && !Qr\) void import\('\.\/Qr\.svelte'\)/);
    expect(pair).toMatch(/\{#if pairing && Qr\}<span class="d23real"><Qr text=\{pairing\.link\}/);
    expect(pair).toMatch(/await pairStart\(app\)/);
  });
  it('three steps', () => {
    expect(WD23.pairSteps).toHaveLength(3);
  });
});

describe('round 23 devices: cloud', () => {
  const cloud = read('cloud/CloudPart.svelte');
  it('every provider row has a key', () => {
    expect(cloud).toMatch(/WD23\.addToken/);
    expect(cloud).toMatch(/WD23\.signInMs/);
    expect(cloud).toMatch(/WD23\.removeToken/);
  });
  it('the power switch asks before switching off', () => {
    expect(cloud).toMatch(/else ask\(\{ kind: 'off', server: x \}\);/);
  });
});

describe('round 23 devices: words', () => {
  it('counts and ages read as a person says them', () => {
    expect(WD23.yours(1)).toBe('Your phones and computers · 1');
    expect(WD23.onNetworkOn(1)).toBe('Phones here reach it directly · 1 address');
    expect(WD23.onNetworkOn(2)).toBe('Phones here reach it directly · 2 addresses');
    expect(WD23.seen('2h')).toBe('Seen 2h ago');
    expect(WD23.seen('now')).toBe('Seen just now');
    expect(WD23.seen('3 Dec')).toBe('Seen on 3 Dec');
  });
});
