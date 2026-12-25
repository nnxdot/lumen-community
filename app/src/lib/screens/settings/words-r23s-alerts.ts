// Round 23 settings, lane alerts: the words of Notifications and Spending as redrawn
// (lumen-next-drawings/r23-settings/index.html "notifications" and "spending", polish.html 11, 12 and 13). Today's words
// that stay the same are still read from words-notify.ts, words-r9.ts and words-spend*.ts.
import type { AlertKind } from '../../protocol/types';

export const WRA = {
  // ---------- Notifications ----------
  paneText: 'When Lumen tells you something, and when it stays quiet.',
  tellHead: 'Tell me when',
  kinds: {
    request: 'An agent asks to run something',
    question: 'An agent asks a question',
    failure: 'An agent fails',
    review: 'Changes are ready to review',
  } satisfies Record<AlertKind, string>,
  plan: 'A plan passes 80%, then 95%',
  planSub: 'Kept on this device',
  quietHead: 'Quiet',
  quietRow: 'Quiet hours',
  quietClock: "By this computer's clock",
  /** "10 PM to 7 AM", and "· on now" while the hours are on and now is inside them. */
  quietSpan: (from: string, to: string) => `${from} to ${to}`,
  onNow: 'on now',
  clockLabel: 'Quiet hours across the day',
  startLabel: 'Quiet hours start',
  endLabel: 'Quiet hours end',
  nowLabel: (t: string) => `Now, ${t}`,
  pause: 'Pause all notifications',
  pauseText: 'Until you turn this off. The tray has the same switch.',
  pauseTextMac: 'Until you turn this off. The menu bar has the same switch.',
  pauseTextNoTray: 'Until you turn this off.',
  phonesHead: 'Phones with Lumen closed',
  phoneGets: (name: string) => `${name} gets pushes`,
  lastOne: (when: string, relay: boolean) => (relay ? `The last one ${when} ago, through the relay` : `The last one ${when} ago`),
  noneSent: 'None sent yet',
  phoneOff: 'Turn on "Notify me when Lumen is closed" on the phone',
  noPhones: 'No phone is paired yet. Pair one in Devices, then turn on "Notify me when Lumen is closed" on it.',
  removed: 'A device no longer paired',
  needsRelay: 'Pushes go through a relay. Set one in Devices to reach these phones while Lumen is closed.',

  // ---------- Spending ----------
  spendText: 'What agents cost. Kept by this computer, so every device sees the same.',
  forecast: 'forecast',
  noForecast: 'a forecast after the first day',
  range: 'Show',
  ranges: { month: 'Month', week: 'Week', day: 'Day' } as const,
  byDayLabel: 'Spend by day and agent',
  dayBar: (day: string, fig: string) => `${day}: ${fig}`,
  today: 'Today',
  rest: 'Other agents',
  noneInRange: { month: 'Nothing spent this month yet.', week: 'Nothing spent in the last 7 days.', day: 'Nothing spent today yet.' } as const,
  noDaily: 'This engine keeps no figures by day yet, so only the month is shown.',
  openSpending: 'Open Spending',
  spark: (month: string) => `${month} so far, day by day`,
  budgetsHead: 'Budgets',
  allMonthly: 'All agents, each month',
  pastWarn: 'past 80%',
  reached: 'reached, new turns wait',
  forProject: 'A budget for a project',
  setAll: 'Set',
  add: 'Add',
};
