// node tests/theme-guards-radii.mjs: writes tests/theme-guards-radii.json, the corners each file under src/lib writes in
// pixels today (tests/theme-guards.test.ts lets no file have more, and no new file any). Run it after taking some out.
import fs from 'node:fs';
import path from 'node:path';
import { APP, LIB, libFiles, pixelRadii } from './theme-scan.ts';

/** @type {Record<string, number>} */
const out = {};
for (const f of libFiles()) {
  const n = pixelRadii(fs.readFileSync(path.join(LIB, f), 'utf8')).length;
  if (n) out[f] = n;
}
fs.writeFileSync(path.join(APP, 'tests/theme-guards-radii.json'), JSON.stringify(out, null, 2) + '\n');
console.log(`${Object.keys(out).length} files, ${Object.values(out).reduce((a, b) => a + b, 0)} corners in pixels`);
