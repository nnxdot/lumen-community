// Round 15 (lane about): the device in the hand, as the shell says it (its name and its system), with the system's
// version read from the web view's own user agent (the shell does not say it): for About on a phone, a tablet or a
// Fold, and for Copy details there.
import { getShell } from '../../shell/index';

export type ThisPhone = { name: string; os: string; version: string | null };

/** The system's version in a user agent: "15" from "Android 15", "18.1" from "iPhone OS 18_1"; null where it isn't. */
export function osVersion(os: string, ua: string): string | null {
  if (os === 'android') return /Android[\s/]+(\d+(?:\.\d+){0,2})/i.exec(ua)?.[1] ?? null;
  if (os === 'ios') return /(?:iPhone|iPad|CPU) OS (\d+(?:_\d+){0,2})/i.exec(ua)?.[1].replace(/_/g, '.') ?? null;
  return null;
}

/** The phone's own name and system, or null where this app is a computer's or the shell cannot say. */
export async function readPhone(): Promise<ThisPhone | null> {
  try {
    const i = await (await getShell()).info();
    if (i.kind !== 'client') return null;
    return { name: i.deviceName.trim(), os: i.os, version: osVersion(i.os, typeof navigator !== 'undefined' ? navigator.userAgent : '') };
  } catch {
    return null;
  }
}
