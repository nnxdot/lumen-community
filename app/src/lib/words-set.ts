// The words of the set (docs/SET.md): her devices and computers, joining, guests, and how each computer is reached.
// The same rules as words.ts. Small: the sidebar's machine states read it.
import type * as P from './protocol/types';

const clock = (t: number) => new Intl.DateTimeFormat('en-GB', { hour: '2-digit', minute: '2-digit' }).format(t);

export const WSET = {
  link: {
    this: 'This computer',
    direct: 'Connected directly',
    relay: 'Connected through the relay',
    connecting: 'Connecting…',
    unreachable: "Can't be reached",
  } as Record<P.LinkHow, string>,
  since: (t: number) => `since ${clock(t)}`,
  /** A machine's state in a few words, for the sidebar and the phone's Machines page. */
  machine: (m: P.Machine, s: P.SetMember | undefined): string => {
    if (m.self) return 'This computer';
    if (!s?.link) return m.online ? 'Connected' : "Can't be reached";
    const w = WSET.link[s.link] ?? s.link;
    return s.link === 'unreachable' && s.since ? `${w} ${WSET.since(s.since)}` : w;
  },
  /** What is refused while a computer can't be reached, and why. */
  offline: (name: string, s: P.SetMember | undefined) =>
    `${name} can't be reached${s?.since ? ` ${WSET.since(s.since)}` : ''}${s?.why ? `: ${s.why}` : ''}. Its threads show as they were. Nothing is sent to it until it is back.`,
};

/** The set's row for a machine, by its machine id. */
export const memberOf = (set: P.SetState | null, machineId: string): P.SetMember | undefined =>
  set?.members.find((m) => m.kind === 'computer' && m.machine === machineId);
