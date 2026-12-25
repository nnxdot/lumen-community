// r24-tailscale (docs/reports/R24-TAILSCALE.md): the app's side of Tailscale.
//   - a route's kind by its address, a route she types read or refused, and moving one up or down (devices/routes.ts);
//   - the stand-in's Tailscale (?tailscale=…): a scene's tailnet, set.routes keeping her order and her added routes,
//     remote.tailscale switching what the links carry; and the route choice the browser stand-in makes from ?route;
//   - the Settings rows say what each state should (words), and every file this lane added takes its colours from the
//     theme's tokens.
// The route race itself (all direct routes at once, a 500 ms shared head start, 2.5 s each, the relay after, then
// back to a direct route) is the engine's and the phone's Rust (lumen-client/src/routes.rs, tests written there).
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';
import { hostOf, isTailnet, kindOf, moved, readRoute, withAdded, without } from '../src/lib/devices/routes';
import { WTS, routeLabel } from '../src/lib/devices/words-r24-tailscale';
import { demo } from '../src/lib/engine/mock/demo';
import { SCENES, handle, seed, setState } from '../src/lib/engine/mock/tailscale';
import { pickBrowser } from '../src/lib/engine/browser';
import { reached } from '../src/lib/phone/route.svelte';
import type { PeerRoute, SetState } from '../src/lib/protocol/types';
import { EngineError } from '../src/lib/protocol/types';

const LIB = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../src/lib');
const read = (f: string) => fs.readFileSync(path.join(LIB, f), 'utf8');

describe('a route by its address', () => {
  it('reads the host', () => {
    expect(hostOf('192.168.1.20:47611')).toBe('192.168.1.20');
    expect(hostOf('[fd7a:115c:a1e0::1]:47611')).toBe('fd7a:115c:a1e0::1');
    expect(hostOf('workpc.tail1234.ts.net')).toBe('workpc.tail1234.ts.net');
  });
  it('knows Tailscale by its ranges and MagicDNS names', () => {
    expect(kindOf('100.101.7.9:47611')).toBe('tailscale');
    expect(kindOf('100.64.0.1:47611')).toBe('tailscale');
    expect(kindOf('100.127.255.255:47611')).toBe('tailscale');
    expect(kindOf('100.63.0.1:47611')).toBe('network');
    expect(kindOf('100.128.0.1:47611')).toBe('network');
    expect(kindOf('[fd7a:115c:a1e0::6c01:709]:47611')).toBe('tailscale');
    expect(kindOf('[fd7a:115c:a1e1::1]:47611')).toBe('network');
    expect(kindOf('workpc.tail1234.ts.net:47611')).toBe('tailscale');
    expect(kindOf('WORKPC.TAIL1234.TS.NET.:47611')).toBe('tailscale');
    expect(isTailnet('ts.net')).toBe(false);
    expect(kindOf('mac-mini.local:47611')).toBe('network');
    expect(kindOf('192.168.1.20:47611')).toBe('network');
  });
});

describe('a route she types', () => {
  it('is read as the engine keeps it', () => {
    expect(readRoute('workpc.tail1234.ts.net')).toBe('workpc.tail1234.ts.net:47611');
    expect(readRoute(' 100.101.7.9:47700 ')).toBe('100.101.7.9:47700');
    expect(readRoute('Box.Example.:8443')).toBe('box.example:8443');
    expect(readRoute('fd7a:115c:a1e0::1')).toBe('[fd7a:115c:a1e0::1]:47611');
    expect(readRoute('[fd7a:115c:a1e0::1]:9')).toBe('[fd7a:115c:a1e0::1]:9');
  });
  it('is refused when it cannot be one', () => {
    for (const bad of ['', 'https://box', 'box/v1', 'a b', 'box:0', 'box:70000', '-box', 'user@box', 'box:port', '[zz]:1']) expect(readRoute(bad), bad).toBeNull();
  });
  it('the label drops only the default port', () => {
    expect(routeLabel({ address: '100.101.7.9:47611' })).toBe('100.101.7.9');
    expect(routeLabel({ address: '100.101.7.9:47700' })).toBe('100.101.7.9:47700');
  });
});

describe('moving, adding and removing routes', () => {
  const rs: PeerRoute[] = [
    { address: '192.168.1.31:47611', kind: 'network' },
    { address: '100.88.1.2:47611', kind: 'tailscale' },
    { address: 'box.example:47611', kind: 'added', added: true },
  ];
  it('moves one up or down, and not past an end', () => {
    expect(moved(rs, 1, -1)).toEqual(['100.88.1.2:47611', '192.168.1.31:47611', 'box.example:47611']);
    expect(moved(rs, 1, 1)).toEqual(['192.168.1.31:47611', 'box.example:47611', '100.88.1.2:47611']);
    expect(moved(rs, 0, -1)).toEqual(rs.map((r) => r.address));
    expect(moved(rs, 2, 1)).toEqual(rs.map((r) => r.address));
  });
  it('adds one she types at the end, once', () => {
    expect(withAdded(rs, 'workpc.tail1234.ts.net')).toEqual([...rs.map((r) => r.address), 'workpc.tail1234.ts.net:47611']);
    expect(withAdded(rs, 'BOX.example')).toBeNull();
    expect(withAdded(rs, 'not an address')).toBeNull();
  });
  it('removes one', () => {
    expect(without(rs, 'box.example:47611')).toEqual(['192.168.1.31:47611', '100.88.1.2:47611']);
  });
});

describe('the stand-in: this computer on a tailnet', () => {
  it('each scene says its tailnet, and links carry it only while on and used', () => {
    for (const s of SCENES) {
      const w = demo(0);
      seed(w, s, 0);
      const t = w.remote.tailscale;
      const carried = w.remote.addresses.some((a) => kindOf(a) === 'tailscale');
      if (s === 'none') expect(t).toBeUndefined();
      else expect(t).toBeDefined();
      expect(carried, s).toBe(!!t && t.on && t.use);
      if (s === 'stopped') expect(t?.addresses).toEqual([]);
    }
  });
  it('the exit-node scene says where the relay stops and why', () => {
    const w = demo(0);
    seed(w, 'exit', 0);
    expect(w.remote.relay?.reach).toBe('waiting');
    expect(w.remote.relayStage).toBe('connect');
    expect(w.remote.reachHint).toEqual({ kind: 'exit-node', name: 'amsterdam-box' });
  });
  it('remote.tailscale switches what the links carry, and says so', () => {
    const w = demo(0);
    seed(w, 'on', 0);
    const said: string[] = [];
    handle(w, {}, 'remote.tailscale', { on: false }, 0, (e) => said.push(e));
    expect(w.remote.tailscale?.use).toBe(false);
    expect(w.remote.addresses.some((a) => kindOf(a) === 'tailscale')).toBe(false);
    handle(w, {}, 'remote.tailscale', { on: true }, 0, (e) => said.push(e));
    expect(w.remote.addresses).toContain('mac-mini.tail1234.ts.net:47611');
    expect(said).toEqual(['remote', 'remote']);
  });
});

describe('the stand-in: a computer’s routes', () => {
  const peer = (s: SetState, m: string) => s.members.find((x) => x.machine === m)!;
  it('a computer’s routes: the network’s, then Tailscale’s; the one in use said', () => {
    const w = demo(0);
    const s = setState(w, {}, 0);
    const bb = peer(s, 'm-buildbox');
    expect(bb.routes?.map((r) => r.kind)).toEqual(['network', 'tailscale', 'tailscale']);
    expect(bb.route).toEqual({ address: '100.77.3.4:47611', kind: 'tailscale' });
    expect(peer(s, 'm-workpc').route).toBeUndefined();
  });
  it('set.routes keeps her order and what she added, and refuses what is not an address', () => {
    const w = demo(0);
    const book = {};
    const said: string[] = [];
    const say = (e: string) => said.push(e);
    const before = peer(setState(w, book, 0), 'm-workpc').routes!.map((r) => r.address);
    const mine = withAdded(peer(setState(w, book, 0), 'm-workpc').routes!, 'studio.example:8443')!;
    const order = [mine[1], mine[0], ...mine.slice(2)];
    const s = handle(w, book, 'set.routes', { machineId: 'm-workpc', routes: order, order: 'saved' }, 0, say) as SetState;
    const c = peer(s, 'm-workpc');
    expect(c.routes!.map((r) => r.address)).toEqual(order);
    expect(c.routes!.find((r) => r.address === 'studio.example:8443')).toEqual({ address: 'studio.example:8443', kind: 'added', added: true });
    expect(c.routeOrder).toBe('saved');
    expect(said).toEqual(['set']);
    // A route it says that her list leaves out stays, after hers.
    const s2 = handle(w, book, 'set.routes', { machineId: 'm-workpc', routes: [before[1]] }, 0, say) as SetState;
    expect(peer(s2, 'm-workpc').routes![0].address).toBe(before[1]);
    expect(peer(s2, 'm-workpc').routes!.map((r) => r.address).sort()).toEqual([...before].sort());
    expect(() => handle(w, book, 'set.routes', { machineId: 'm-workpc', routes: ['https://x'] }, 0, say)).toThrow(EngineError);
    expect(() => handle(w, book, 'set.routes', { machineId: 'nope', routes: [] }, 0, say)).toThrow(EngineError);
  });
  it('a method that is not this part’s is left to the mock', () => {
    expect(handle(demo(0), {}, 'thread.send', {}, 0, () => {})).toBeNull();
  });
});

describe('the browser stand-in’s route choice', () => {
  it('says the route the phone came by, and the Tailscale part only when asked', () => {
    const pick = (q: string) => pickBrowser(new URLSearchParams(q));
    pick('shell=client&route=tailscale');
    expect(reached.route).toBe('tailscale');
    pick('shell=client&route=relay');
    expect(reached.route).toBe('relay');
    pick('shell=client&route=elsewhere');
    expect(reached.route).toBe('network');
  });
});

describe('the Settings rows’ words', () => {
  it('each state of the Tailscale row says something of its own', () => {
    const lines = [WTS.tsOn('mac-mini.tail1234.ts.net', '100.101.7.9'), WTS.tsUnused, WTS.tsStopped, WTS.tsNone, WTS.tsAdapter];
    expect(new Set(lines).size).toBe(lines.length);
    expect(WTS.tsOn('mac-mini.tail1234.ts.net', '100.101.7.9')).toBe('mac-mini.tail1234.ts.net · 100.101.7.9');
    expect(WTS.tsOn(undefined, '100.101.7.9')).toBe('100.101.7.9');
  });
  it('every relay stage and route kind has words', () => {
    for (const s of ['name', 'connect', 'secure', 'relay', 'answer'] as const) expect(WTS.stage[s]).toMatch(/\w/);
    for (const k of ['network', 'tailscale', 'added', 'relay'] as const) {
      expect(WTS.kind[k]).toMatch(/\w/);
      expect(WTS.via[k]).toMatch(/\w/);
    }
    expect(WTS.hintExit('amsterdam-box')).toContain('amsterdam-box');
  });
  it('the rows are mounted where they belong, and only with the engine’s Tailscale part', () => {
    expect(read('screens/settings/DevicesPart.svelte')).toMatch(/<TailscaleRow \/>/);
    expect(read('devices/DeviceCards.svelte')).toMatch(/c\.peer && app\.has\('tailscale'\)\}<PeerRoutes/);
    expect(read('devices/TailscaleRow.svelte')).toMatch(/app\.has\('tailscale'\)/);
    expect(read('devices/RelayRoute.svelte')).toMatch(/r\.relayStage/);
    expect(read('phone/Machines.svelte')).not.toMatch(/WTS\.throughOver/);
    expect(read('fleet/Machines.svelte')).toContain('<PeerRoutes');
  });
});

describe('colours from the theme', () => {
  const FILES = ['devices/TailscaleRow.svelte', 'devices/PeerRoutes.svelte', 'devices/r24-tailscale.css', 'devices/words-r24-tailscale.ts', 'devices/routes.ts'];
  for (const f of FILES)
    it(f, () => {
      const text = read(f).replace(/\/\/.*$/gm, '').replace(/var\(--[\w-]+[^)]*\)/g, 'var()');
      expect(text).not.toMatch(/[:=(\s]#[0-9a-fA-F]{3,8}\b(?![\w-])/);
      expect(text).not.toMatch(/\b(?:rgba?|hsla?|oklch)\(/i);
      if (f.endsWith('.css')) expect(text.match(/border-radius:\s*\d+px/g) ?? []).toEqual([]);
    });
});
