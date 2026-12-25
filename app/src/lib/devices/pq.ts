// CRYPTO.md "Links": the small line under a device or a linked computer in Settings → Devices that says how its
// connection is protected, in Lumen's own words.
import { WP } from '../words-phone';

export interface PqMark {
  pq?: boolean;
  pqSeen?: boolean;
  pqRefusedAt?: number;
}

/** The line, and whether it is a warning; null when there is nothing to say (an older engine, or this computer). */
export function pqLine(m: PqMark, kind: 'device' | 'computer', engineHasPq: boolean): { text: string; warn: boolean } | null {
  if (!engineHasPq) return null;
  if (m.pqRefusedAt !== undefined) return { text: kind === 'device' ? WP.pqRefused : WP.pqRefusedComputer, warn: true };
  if (m.pq === true) return { text: WP.pqOn, warn: false };
  if (m.pq === false || !m.pqSeen) return { text: WP.pqNotYet, warn: true };
  return null;
}
