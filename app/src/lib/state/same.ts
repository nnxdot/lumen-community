// Round 23 (R23-PERF.md 5): whether two values of the engine's JSON are the same, walked rather than written out twice
// as text (`JSON.stringify(a) === JSON.stringify(b)`, which a long reply's steps made cost milliseconds per event). It
// stops at the first difference. As JSON sees them: a field that is undefined is the same as one left out; the order
// of an object's fields doesn't matter (one written out in another order was a difference before: now it is not, so
// nothing is redrawn for it).
export function same(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== 'object' || typeof b !== 'object' || a === null || b === null) {
    // NaN and the infinities are written null by JSON.
    return typeof a === 'number' && typeof b === 'number' ? !Number.isFinite(a) && !Number.isFinite(b) : false;
  }
  const aa = Array.isArray(a);
  if (aa !== Array.isArray(b)) return false;
  if (aa) {
    const x = a as unknown[], y = b as unknown[];
    if (x.length !== y.length) return false;
    for (let i = 0; i < x.length; i++) if (!same(x[i] ?? null, y[i] ?? null)) return false;
    return true;
  }
  const x = a as Record<string, unknown>, y = b as Record<string, unknown>;
  let n = 0;
  for (const k in x) {
    const v = x[k];
    if (v === undefined || typeof v === 'function') continue;
    n++;
    if (!same(v, y[k])) return false;
  }
  for (const k in y) if (y[k] !== undefined && typeof y[k] !== 'function') n--;
  return n === 0;
}
