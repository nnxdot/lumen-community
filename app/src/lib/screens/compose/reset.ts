// Keep the same UUID across a timeout, a dismissed sheet or a retry from the composer.
const attempts = new WeakMap<object, Map<string, string>>();
export function resetAttempt(app: object, revision: string) {
  let keys = attempts.get(app);
  if (!keys) attempts.set(app, keys = new Map());
  let id = keys.get(revision);
  if (!id) {
    const bytes = crypto.getRandomValues(new Uint8Array(16));
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    id = Array.from(bytes, (b,i) => ([4,6,8,10].includes(i) ? '-' : '') + b.toString(16).padStart(2, '0')).join('');
    keys.set(revision, id);
  }
  return id;
}
export function clearAttempt(app: object, revision: string) {
  attempts.get(app)?.delete(revision);
}
