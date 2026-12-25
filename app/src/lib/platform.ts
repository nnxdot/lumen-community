// Which computer the app runs on, for the modifier key's name. Windows first: when unsure, it is Ctrl.
export type Os = 'mac' | 'windows' | 'linux';

/** An iPad's web view: it says "Macintosh" (a desktop-class user agent) but has a touch screen, which a Mac has not.
 *  Round 21 (lane ios): every test for a phone or tablet by its user agent must count it too. */
export const iPadWebView = (): boolean =>
  typeof navigator !== 'undefined' && /macintosh/i.test(navigator.userAgent) && navigator.maxTouchPoints > 1;

export function detectOs(search?: URLSearchParams): Os {
  const forced = search?.get('os');
  if (forced === 'mac' || forced === 'windows' || forced === 'linux') return forced;
  if (typeof navigator === 'undefined') return 'windows';
  const ua = ((navigator as Navigator & { userAgentData?: { platform?: string } }).userAgentData?.platform || navigator.platform || navigator.userAgent || '').toLowerCase();
  if (ua.includes('mac')) return 'mac';
  if (ua.includes('linux') || ua.includes('x11')) return 'linux';
  return 'windows';
}

/** The modifier as shown in key caps and tooltips: the Command sign on a Mac, "Ctrl" elsewhere. */
export const modName = (os: Os) => (os === 'mac' ? '⌘' : 'Ctrl');
/** "⌘K" on a Mac, "Ctrl K" elsewhere. */
export const withMod = (os: Os, key: string) => (os === 'mac' ? `⌘${key}` : `Ctrl ${key}`);
