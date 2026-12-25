// Round 26 (lane inbox, Sam's 8, "some way to tell what project belongs to what device"): which computer a project is
// on, for the project pickers, and which computer's mark a row carries. With one computer nothing changes.
import type { Machine, Project, ThreadShell } from "../protocol/types";

/** A computer's icon from the app's own pack: this computer a screen, a Linux one a server, the others a laptop. */
export const machineIcon = (m: Pick<Machine, "self" | "os">) =>
  m.self ? "monitor" : m.os === "linux" ? "server" : "laptop";

export interface ComputerGroup {
  machine: Machine | null;
  projects: Project[];
}

/** The projects under each computer, this computer first, then the others in the set's order; a project whose threads
 *  also run on another computer shows under both. A project on a computer the set no longer lists goes last, under no
 *  name. Empty computers are left out. */
export function byComputer(
  projects: readonly Project[],
  machines: readonly Machine[],
  shells: Iterable<ThreadShell> = [],
): ComputerGroup[] {
  const on = new Map<string, Set<string>>();
  const add = (pid: string, mid: string | undefined) => {
    if (!mid) return;
    const s = on.get(pid) ?? new Set<string>();
    s.add(mid);
    on.set(pid, s);
  };
  for (const p of projects) add(p.id, p.machineId);
  for (const s of shells) if (s.projectId && !s.archived) add(s.projectId, s.machineId);
  const order = [...machines].sort((a, b) => Number(b.self) - Number(a.self));
  const out: ComputerGroup[] = order.map((machine) => ({ machine, projects: [] }));
  const known = new Map(out.map((g) => [g.machine!.id, g.projects]));
  const lost: Project[] = [];
  for (const p of projects) {
    let found = false;
    for (const id of on.get(p.id) ?? []) {
      const group = known.get(id);
      if (group) {
        group.push(p);
        found = true;
      }
    }
    if (!found) lost.push(p);
  }
  if (lost.length) out.push({ machine: null, projects: lost });
  return out.filter((g) => g.projects.length);
}

/** The computer a row's mark names: the thread's, when the set has more than one and it is not the one in use. */
export function awayMachine(
  machines: readonly Machine[],
  m: Machine | undefined,
): Machine | undefined {
  return machines.length > 1 && m && !m.self ? m : undefined;
}
