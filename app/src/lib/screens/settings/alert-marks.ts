// Polish 11 (lumen-next-drawings/r23-settings/polish.html): each alert row in Notifications carries the mark and colour
// the Inbox gives that state, so the two read as one. The Inbox's own table is in screens/InboxRow.svelte (MARK) and
// phone/PRow.svelte; tests/alerts-r23s.test.ts checks this one against InboxRow's, so they can't drift apart. A plan
// limit has no Inbox row: its mark is the hourglass, in the grey the Inbox gives a state that doesn't need you.
import type { AlertKind } from '../../protocol/types';

/** The tone names are the Inbox's (`.rc.rt-<tone>` in places/places.css). */
export type AlertTone = 'amber' | 'ask' | 'red' | 'green' | 'grey';
export const ALERT_MARKS: Record<AlertKind | 'plan', { icon: string; tone: AlertTone }> = {
  request: { icon: 'shield-alert', tone: 'amber' },
  question: { icon: 'message-square', tone: 'ask' },
  failure: { icon: 'circle-x', tone: 'red' },
  review: { icon: 'git-pull-request', tone: 'green' },
  plan: { icon: 'hourglass', tone: 'grey' },
};
