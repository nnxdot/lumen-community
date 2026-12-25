import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';
import { describe, expect, it } from 'vitest';
import { ownToString } from '../frozen-prototype.ts';

/** Runs strict code in a fresh context whose Object.prototype is frozen, as Tauri's freezePrototype does. */
function frozen(code: string): unknown {
  return runInNewContext(`'use strict'; Object.freeze(Object.prototype); ${code}`);
}

describe('writes of toString under a frozen Object.prototype', () => {
  it('throw as the libraries wrote them, and work once rewritten', () => {
    const plain = 'var o = {}; o.toString = function () { return "x"; }; o.toString()';
    expect(() => frozen(plain)).toThrow(/read only property 'toString'/);
    const r = ownToString(plain);
    expect(r.count).toBe(1);
    expect(frozen(r.code)).toBe('x');

    const proto = 'function F() {} F.prototype.toString = function () { return "f"; }; String(new F()) + ({}).toString()';
    expect(frozen(ownToString(proto).code)).toBe('f[object Object]');
  });

  it('leave other code alone', () => {
    for (const s of ['a.toString()', 'a.toString==b', 'a.toString=>b', 'xa.toStringy=1', 'o.toStrings=1']) {
      expect(ownToString(s)).toEqual({ code: s, count: 0 });
    }
  });

  it('cover xterm.js and qrcode-generator as installed', () => {
    for (const [file, n] of [
      ['node_modules/@xterm/xterm/lib/xterm.mjs', 1],
      ['node_modules/qrcode-generator/dist/qrcode.mjs', 2],
    ] as const) {
      const src = readFileSync(new URL(`../${file}`, import.meta.url), 'utf8');
      const r = ownToString(src);
      expect(r.count, file).toBe(n);
    }
  });
});
