// Ages and durations, written short: "now", "6m", "1h", "12d"; "0.4s", "41s", "2m 14s", "1h 04m".
const S = 1000,
  M = 60 * S,
  H = 60 * M,
  D = 24 * H;

export function age(at: number, now: number): string {
  const d = Math.max(0, now - at);
  if (d < 45 * S) return 'now';
  if (d < H) return `${Math.max(1, Math.round(d / M))}m`;
  if (d < D) return `${Math.floor(d / H)}h`;
  if (d < 60 * D) return `${Math.floor(d / D)}d`;
  return new Date(at).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });
}

export function duration(ms: number): string {
  if (ms < 10 * S) return `${(Math.max(0, ms) / S).toFixed(1)}s`;
  if (ms < M) return `${Math.round(ms / S)}s`;
  if (ms < H) {
    const m = Math.floor(ms / M),
      s = Math.floor((ms % M) / S);
    return `${m}m ${String(s).padStart(2, '0')}s`;
  }
  const h = Math.floor(ms / H),
    m = Math.floor((ms % H) / M);
  return h >= 100 ? `${new Intl.NumberFormat('en-GB').format(h)} hours` : `${h}h ${String(m).padStart(2, '0')}m`;
}

/** 18:00 today, or 09:00 tomorrow when it is already past 17:00. */
export function snoozeTime(now: number): { at: number; words: string } {
  const d = new Date(now);
  const six = new Date(d.getFullYear(), d.getMonth(), d.getDate(), 18, 0, 0, 0);
  if (d.getHours() < 17) return { at: six.getTime(), words: '18:00' };
  const nine = new Date(d.getFullYear(), d.getMonth(), d.getDate() + 1, 9, 0, 0, 0);
  return { at: nine.getTime(), words: 'tomorrow, 09:00' };
}
