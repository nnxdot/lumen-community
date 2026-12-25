// The app runs with Tauri's `freezePrototype` (tauri.conf.json): Object.prototype is frozen. Then a plain write such as
// `o.toString = f`, on an object whose own `toString` comes from Object.prototype, throws in strict code ("Cannot
// assign to read only property 'toString'"), as a frozen prototype's read-only property cannot be shadowed by an
// assignment. xterm.js 6 does that when it loads (its key-code names), so the terminal never opened in the app, and
// qrcode-generator does it in its byte streams. A browser does not freeze the prototype, so the checks never saw it.
//
// Before each such write in those libraries, the object is given its own writable `toString` with
// Object.defineProperty, which a frozen prototype allows; the write then works as the library meant.

/** The libraries rewritten: their files under node_modules. */
const LIBS = /[\\/]node_modules[\\/](@xterm[\\/]xterm|qrcode-generator)[\\/]/;

/** `a.toString =` or `a.b.c.toString=`, not part of a longer name, a comparison or an arrow. */
const WRITE = /(?<![\w$.])([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)\.toString\s*=(?![=>])/g;

/** The code with every write of `toString` made safe under a frozen Object.prototype, and how many there were. */
export function ownToString(code: string): { code: string; count: number } {
  let count = 0;
  const out = code.replace(WRITE, (_, target: string) => {
    count++;
    return `Object.defineProperty(${target},"toString",{writable:!0,configurable:!0,enumerable:!0}).toString=`;
  });
  return { code: out, count };
}

/** The Vite plugin: applied to the two libraries only. */
export const frozenPrototype = {
  name: 'lumen-frozen-prototype',
  enforce: 'pre' as const,
  transform(code: string, id: string) {
    if (!LIBS.test(id.split('?')[0])) return null;
    const r = ownToString(code);
    return r.count ? { code: r.code, map: null } : null;
  },
};
