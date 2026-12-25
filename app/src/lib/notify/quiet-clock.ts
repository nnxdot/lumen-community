// Polish 12 (lumen-next-drawings/r23-settings/polish.html): quiet hours drawn on a bar of the whole day. Pure, so the
// rules are tested apart from the page. Times are minutes after midnight, as the engine keeps them (NOTIFY.md:
// from later than to crosses midnight; from equal to to is no quiet hours at all).

export const DAY = 24 * 60;
/** What a drag snaps to, and what one arrow key moves. */
export const STEP = 15;
/** What Page Up and Page Down move. */
export const BIG = 60;

/** The shaded parts of the bar, as percentages of the day: one, or two when the hours cross midnight. */
export function shaded(from: number, to: number): { left: number; width: number }[] {
  if (from === to) return [];
  const pct = (m: number) => (m / DAY) * 100;
  if (from < to) return [{ left: pct(from), width: pct(to - from) }];
  return [
    { left: 0, width: pct(to) },
    { left: pct(from), width: 100 - pct(from) },
  ].filter((s) => s.width > 0);
}

/** Whether a minute of the day is inside the quiet hours (from inclusive, to exclusive). */
export function inside(from: number, to: number, now: number): boolean {
  if (from === to) return false;
  return from < to ? now >= from && now < to : now >= from || now < to;
}

/** A minute of the day kept inside the day, snapped to `step`; 24:00 is midnight. */
export function snap(m: number, step = STEP): number {
  const s = Math.round(m / step) * step;
  return ((s % DAY) + DAY) % DAY;
}

/** The minute under a point on the bar, from its fraction across (0 to 1), snapped. */
export function atFraction(f: number, step = STEP): number {
  return snap(Math.min(1, Math.max(0, f)) * DAY, step);
}

/** A key on a handle: the new minute, or null for a key the handle doesn't take. Wraps round midnight. */
export function keyed(m: number, key: string): number | null {
  const by: Record<string, number> = { ArrowRight: STEP, ArrowUp: STEP, ArrowLeft: -STEP, ArrowDown: -STEP, PageUp: BIG, PageDown: -BIG };
  if (key in by) return snap(m + by[key]);
  if (key === 'Home') return 0;
  if (key === 'End') return DAY - STEP;
  return null;
}

/** A minute of the day as this device says a time ("10 PM", "10:30 PM", or "22:00" where the day has 24 hours). */
export function clockWord(m: number, locale?: string): string {
  const d = new Date(2000, 0, 1, Math.floor(m / 60), m % 60);
  const f = new Intl.DateTimeFormat(locale, { hour: 'numeric', minute: '2-digit' });
  const s = f.format(d);
  // "10:00 PM" reads as "10 PM" where the clock has AM and PM; a 24-hour clock keeps its ":00".
  return m % 60 === 0 && /[AaPp]\.?\s?[Mm]/.test(s) ? s.replace(/:00(?=\D)/, '') : s;
}

/** An hour for the marks under the bar ("12 AM", "6 PM"; "00", "18" on a 24-hour clock). */
export function tickWord(m: number, locale?: string): string {
  return new Intl.DateTimeFormat(locale, { hour: 'numeric' }).format(new Date(2000, 0, 1, Math.floor(m / 60) % 24));
}

/** The marks under the bar: midnight, 6, noon, 18 and midnight again. */
export const TICKS = [0, 360, 720, 1080, DAY];
