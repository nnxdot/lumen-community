// Round 26 (lane inbox, Sam's 31 and 8): the words of the Inbox as one list grouped by state, its filter chips, and
// which computer a project and a thread are on.
import type { Group } from "./inbox/groups";

export const WR26 = {
  /** Each group's head, in the order she acts on them. */
  group: { need: "Needs you", working: "Working", changed: "Changed", done: "Done" } as Record<Group, string>,
  markRead: "Mark read",
  markReadTip: "Mark every thread in Changed as read",
  /** The Done group's fold, for a screen reader. */
  showDone: "Show what is done",
  hideDone: "Hide what is done",
  /** The filter key while a filter is set. */
  filterOn: "Filter, one is set",
  /** A chosen filter's chip: a press takes it away. */
  clearFilter: (name: string) => `Stop showing only ${name}`,
  /** The filter key's computer choices. */
  computer: "Computer",
  allComputers: "All computers",
  online: "Online",
  offline: "Offline",
  /** A row's computer mark and its tip. */
  onComputer: (name: string) => `On ${name}`,
  /** A project's group heading in a project picker: the computer, and for a screen reader whether it is online. */
  computerGroup: (name: string, online: boolean) => `${name}, ${online ? "online" : "offline"}`,
} as const;
