// Round 26, lane boat (Sam's 30): every word of the built-in add-on Boat sandboxes: the head's chip, the steps' mark,
// the card, the bottom bar's key and its pop-up, the phone's row and sheet, the list's mark, and its row in Settings.
const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

/** "12m", "3h 05m": how long, to the minute. */
export function upFor(ms: number): string {
  const m = Math.max(1, Math.round(ms / 60_000));
  if (m < 60) return `${m}m`;
  const h = Math.floor(m / 60);
  return h >= 48 ? `${Math.floor(h / 24)}d ${h % 24}h` : `${h}h ${String(m % 60).padStart(2, '0')}m`;
}

/** "$0.01", "$4.12", "$1,204": dollars as boat bills them. */
export function usd(d: number): string {
  if (d > 0 && d < 0.01) return '<$0.01';
  return `$${new Intl.NumberFormat('en-US', { minimumFractionDigits: d >= 1000 ? 0 : 2, maximumFractionDigits: d >= 1000 ? 0 : 2 }).format(d)}`;
}

/** "20 Dec": a day, short. */
export const day = (t: number) => new Date(t).toLocaleDateString('en-GB', { day: 'numeric', month: 'short' });

/** boat's own word for a state, as she reads it. */
const STATES: Record<string, string> = {
  running: 'Running',
  ready: 'Running',
  idle: 'Running',
  cloning: 'Starting',
  init: 'Starting',
  provisioning: 'Starting',
  provisioned: 'Starting',
  archiving: 'Stopping',
  archived: 'Stopped',
  stopping: 'Stopping',
  stopped: 'Stopped',
  error: 'Failed',
};
export const stateWord = (s: string, running: boolean) => STATES[s] ?? (running ? 'Running' : 'Stopped');

export const WB = {
  noLink: 'No linked thread',
  usage: 'Monthly usage',
  countdown: (time: string) => `Auto-stop in ${time}`,
  disk: (date: string) => `Disk kept until ${date}`,
  interrupt: (agent: string) => `${agent} is active in a linked thread. Stopping this sandbox may interrupt its work.`,
  stopRisk: 'Stopping ends any processes still running inside. Boat keeps the disk.',

  name: 'Boat sandboxes',
  /** The bottom bar's key. */
  key: 'Boat sandboxes',
  keyTip: (n: number) => (n ? `${plural(n, 'boat sandbox', 'boat sandboxes')} running` : 'No boat sandbox is running'),
  running: 'Running',
  stopped: 'Stopped',
  none: 'No sandboxes yet',
  noneLine: 'When an agent starts one with boat new, it shows here.',
  noneRunning: 'None is running now.',
  noThread: 'No thread is using it',
  soFar: (c: string) => `${c} so far`,
  stopsIn: (d: string) => `stops by itself in ${d}`,
  stoppedAgo: (a: string) => (a === 'now' ? 'Stopped just now' : `Stopped ${a} ago`),
  stoppedOn: (d: string) => `Stopped on ${d}`,
  keptUntil: (d: string) => `its disk is kept until ${d}`,
  month: (used: string, of?: string) => (of ? `${used} of ${of} used this month` : `${used} used this month`),
  monthNone: 'boat says nothing of this month yet.',
  settings: 'boat settings',
  size: (vcpu?: number, gb?: number, size?: string) => [vcpu ? `${vcpu} vCPU` : '', gb ? `${gb} GB` : '', !vcpu && !gb && size ? size : ''].filter(Boolean),
  desktop: 'Desktop',
  desktopTip: (n: string) => `Open the desktop of ${n} in this computer's browser`,
  desktopOpened: (n: string) => `The desktop of ${n} is opening in your browser on the computer.`,
  stop: 'Stop',
  stopAsk: (n: string) => `Stop ${n}?`,
  stopLine: 'boat keeps its disk, so it can start again.',
  stopYes: 'Stop it',
  keep: 'Keep it',
  stopping: (n: string) => `${n} is stopping. boat keeps its disk.`,
  /** The mark on a step or a row, to a screen reader. */
  inIt: (n: string) => `In the boat sandbox ${n}`,
  chip: (n: string, s: string) => `Boat sandbox ${n}: ${s}`,
  openThread: (t: string) => `Open ${t}`,
  problem: (p: string) => `boat says: ${p}`,
  notFound: 'boat is not on this computer. Install it there and this turns on by itself.',
  builtIn: 'Built in',
  notHere: 'boat not found',
  builtInLine: 'Boat sandboxes is built into Lumen. Turn it off above when you do not want it; it is never removed.',
  /** The phone's row in Machines. */
  row: (n: number) => (n ? `${plural(n, 'sandbox', 'sandboxes')} running` : 'Boat sandboxes'),
  rowSub: (stopped: number, month?: string) => [stopped ? `${stopped} stopped` : '', month ?? ''].filter(Boolean).join(' · ') || 'None is running now',
  /** Settings → Add-ons: its search words (listed in the report). */
  find: ['boat', 'sandbox', 'sandboxes', 'boat.dev', 'cloud machine', 'desktop'],
};
