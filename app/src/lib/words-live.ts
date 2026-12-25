// The words of live cards on a phone (docs/LIVE.md, round 23): Settings, Notifications, "Live cards", and what a
// locked screen shows of them. The cards' own words are the shell's (src-tauri/src/words_live.rs).
export type LiveLock = 'all' | 'project' | 'none';

export const WLC = {
  head: 'Live cards',
  switch: 'Show what agents are doing',
  on: 'While an agent works on one of your computers, a card shows its thread, its step and its time in the status bar, the shade and on the lock screen. A request shows on its own card with Allow once and Deny.',
  off: 'No live cards. Notices still tell you when an agent needs you.',
  stateWord: { on: 'On', off: 'Off' } as const,
  lockHead: 'On the lock screen',
  lockNames: { all: 'Everything', project: 'Project and time', none: 'Nothing' } as Record<LiveLock, string>,
  lockDoes: {
    all: "The thread's title and what the agent is doing, as unlocked.",
    project: "The project and the time only. No thread's title, step or command.",
    none: 'No live card until the phone is unlocked.',
  } as Record<LiveLock, string>,
};
