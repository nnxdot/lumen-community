// Round 27 (lane lists, Sam's 74 and 75): the words of grouping the Inbox and Threads lists.
import type { GroupBy } from "./inbox/grouping";
import type { DayKey } from "./inbox/grouping";

export const WR27L = {
  /** The Group key in the filter row, and its menu's heading. */
  group: "Group",
  groupIs: (by: string) => `Group: ${by}`,
  groupBy: "Group threads by",
  by: { state: "State", project: "Project", computer: "Computer", agent: "Agent", day: "Day", none: "No groups" } as Record<GroupBy, string>,
  helpers: "Helpers under their thread",
  waiting: "Group with the most waiting first",
  /** The phone's filter sheet. */
  groupSheet: "Group",
  /** Day's groups. */
  day: { today: "Today", yesterday: "Yesterday", week: "Earlier this week", month: "Earlier this month", older: "Older" } as Record<DayKey, string>,
  /** State's groups in Threads (the Inbox's own heads are WR26.group); what has nothing going on. */
  other: "Everything else",
  /** A computer's or an agent's group the app no longer lists. */
  otherComputer: "Another computer",
  otherAgent: "Another agent",
  offline: "Offline",
  /** A group's fold, for a screen reader. */
  showGroup: (name: string) => `Show ${name}`,
  hideGroup: (name: string) => `Hide ${name}`,
  /** Under a thread whose helpers work. */
  helpersWorking: (n: number) => (n === 1 ? "1 helper working" : `${n} helpers working`),
  allHelpers: (n: number) => n === 1 ? "1 helper" : `All ${n} helpers`,
  helperState: { waiting: "waiting", working: "working", failure: "failed", finished: "replied", stopped: "stopped" },
  searchHelpers: "Search helpers",
  noHelpers: "No matching helpers",
  helpersOf: (title: string) => `Helpers of ${title}`,
  /** Round 27 (Sam's 96): her own order, by dragging; the way back in the Group key's menu and the phone's sheet. */
  usual: "Back to the usual order",
} as const;
