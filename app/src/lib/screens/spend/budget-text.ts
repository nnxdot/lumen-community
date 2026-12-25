// Round 28, lane spending (Sam's 115): a budget in tokens as its amount field shows it, short and exact ("5M", "1.5M",
// "250k", "1234567"), so the field reads as typed and saves back to the same number. Pure, tested apart.
export function tokenText(n: number): string {
  if (!(n > 0)) return '';
  for (const [d, s] of [
    [1e9, 'B'],
    [1e6, 'M'],
    [1e3, 'k'],
  ] as const) {
    if (n < d) continue;
    const x = n / d;
    // Exact to three places (1.25M, 2.5k); otherwise the whole number, which is exact.
    if (Math.round(x * 1000) / 1000 === x) return `${x}${s}`;
    break;
  }
  return String(n);
}
