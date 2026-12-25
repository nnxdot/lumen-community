// Reusable render results. Limit the source and its pieces, not just the number of keys.
// Scores are relative estimates, not a measurement of browser heap size.
export class TextCache<T> {
  private used = 0;
  private entries = new Map<string, { value: T; weight: number }>();

  constructor(private count: number, private budget: number) {}

  get(key: string) {
    return this.entries.get(key)?.value;
  }

  set(key: string, value: T, weight: number) {
    const old = this.entries.get(key);
    if (old) {
      this.used -= old.weight;
      this.entries.delete(key);
    }
    // One very large paste should neither stay around nor evict the whole working set.
    if (weight > this.budget / 4) return;
    while (this.entries.size >= this.count || this.used + weight > this.budget) {
      const first = this.entries.keys().next();
      if (first.done) break;
      this.used -= this.entries.get(first.value)!.weight;
      this.entries.delete(first.value);
    }
    this.entries.set(key, { value, weight });
    this.used += weight;
  }
}
