// Round 14 (Sam's 13): the state's mark in a phone's and a Fold's row, the computer's mapping (screens/InboxRow.svelte):
// the icon (or 'ring' for the agent comet while it runs, 'dot' when idle) and the colour it is tinted with.
const MARK: Record<string, [string, string]> = {
  request: ['shield-alert', 'amber'],
  waiting: ['shield-alert', 'amber'],
  question: ['message-square', 'ask'],
  review: ['git-pull-request', 'green'],
  failure: ['circle-x', 'red'],
  finished: ['circle-check', 'grey'],
  done: ['circle-check', 'grey'],
};

export function markOf(kind: string | undefined, live: boolean): { icon: string; tone: string } {
  if (live || kind === 'running' || kind === 'working') return { icon: 'ring', tone: 'work' };
  const m = kind ? MARK[kind] : undefined;
  return m ? { icon: m[0], tone: m[1] } : { icon: 'dot', tone: 'grey' };
}

/** Round 22 (Sam, "in inbox show project icon instead of checkmark … if there's one"): a thread whose project has an
 *  icon of its own shows it in the row's circle in place of the state's mark; a small point on its corner keeps the
 *  states that need her (asks to run, asks you, ready for review, failed) in their colour. Null where there is no icon:
 *  the state's mark as before. A working row keeps its comet round the icon. */
const POINT = new Set(['amber', 'ask', 'green', 'red']);
export function projectFace(icon: string | undefined, m: { icon: string; tone: string }): { src: string; point: string | null; ring: boolean } | null {
  if (!icon) return null;
  return { src: icon, point: POINT.has(m.tone) ? m.tone : null, ring: m.icon === 'ring' };
}
