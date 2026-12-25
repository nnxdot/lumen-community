// Round 26 (C4): what the device in the hand is, for the words that name it ("This phone and yours"). The app's own
// rule: the computer's layout is a computer, the phone's a phone. The open Fold's layout is a tablet's too: an Android
// phone's web view says "Mobile" in its user agent and a tablet's doesn't; an iPad's says "Macintosh" with a touch
// screen.
import type { Layout } from '../../state/app.svelte';
import { iPadWebView } from '../../platform';

export type DeviceKind = 'computer' | 'phone' | 'tablet';

export function deviceKind(layout: Layout, ua: string = typeof navigator === 'undefined' ? '' : navigator.userAgent): DeviceKind {
  if (layout === 'computer') return 'computer';
  if (layout === 'phone') return 'phone';
  if (iPadWebView()) return 'tablet';
  return /mobile/i.test(ua) ? 'phone' : 'tablet';
}
