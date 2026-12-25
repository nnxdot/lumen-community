// Settings' list in four groups (round 23, drawing r23-settings "nav"): Your work; This computer and yours; Alerts and
// money; Help. Each pane keeps the feature gate it had (a pane the engine can't fill isn't listed), and Keys is a
// computer's only. The same groups on a computer (SettingsDialog) and on a phone and a Fold (PSettings).
import type { SettingsTab } from '../../state/app.svelte';

export type Pane = Exclude<SettingsTab, 'memory' | 'general'>;
export type GroupId = 'work' | 'here' | 'alerts' | 'help';
export type Group = { id: GroupId; panes: Pane[] };

/** Each pane's icon (through Icon, so a theme's icon set swaps it). */
export const PANE_ICON: Record<Pane, string> = {
  threads: 'inbox',
  conversations: 'message-square',
  voice: 'mic',
  agents: 'bot',
  tools: 'tl-wrench',
  skills: 'tl-plug',
  projects: 'folder',
  appearance: 'sun',
  devices: 'smartphone',
  cloud: 'cl-cloud',
  account: 'shield',
  profile: 'user',
  addons: 'layers',
  notifications: 'bell',
  spending: 'chart-no-axes-column',
  keys: 'keyboard',
  health: 's9h-pulse',
  import: 'download',
  about: 'info',
};

// Shared by desktop, phone, Fold and search results. Each hue follows the active theme.
export const PANE_TONE: Record<Pane, string> = {
  threads: 'acc-tx', conversations: 'blue', voice: 'syn-num', agents: 'edited',
  tools: 'syn-str', skills: 'syn-type', projects: 'green', appearance: 'syn-str',
  devices: 'blue', cloud: 'syn-type', account: 'green', profile: 'edited',
  addons: 'acc-tx', notifications: 'red', spending: 'green', keys: 'edited',
  health: 'syn-num', import: 'syn-type', about: 'blue',
};

export function settingsGroups(has: (feature: string) => boolean, computer: boolean, guest = false): Group[] {
  if (guest) return [
    { id: 'work', panes: ['threads'] },
    { id: 'here', panes: ['appearance', 'devices'] },
    { id: 'alerts', panes: ['notifications'] },
    { id: 'help', panes: ['about'] },
  ];
  const when = <T extends Pane>(ok: boolean, p: T): T[] => (ok ? [p] : []);
  const groups: Group[] = [
    { id: 'work', panes: ['threads', 'conversations', 'voice', 'agents', ...when(has('thread-tools') || has('mcp-servers'), 'tools'), ...when(has('mcp-gateway'), 'skills'), 'projects'] },
    { id: 'here', panes: ['appearance', 'devices', ...when(has('cloud'), 'cloud'), ...when(has('account') || has('github'), 'account'), ...when(!guest && has('account') && has('profiles'), 'profile'), ...when(has('addons'), 'addons')] },
    { id: 'alerts', panes: ['notifications', ...when(has('spend'), 'spending')] },
    { id: 'help', panes: [...when(computer, 'keys'), ...when(has('health'), 'health'), ...when(has('import'), 'import'), 'about'] },
  ];
  return groups.filter((g) => g.panes.length);
}

/** The pane a SettingsTab shows: a project's memory is in Projects, and General and the original threads key both open Inbox. */
export function shownPane(tab: SettingsTab | null | undefined, panes: readonly Pane[]): Pane {
  if (tab === 'memory') return 'projects';
  if (!tab || tab === 'general') return 'threads';
  return panes.includes(tab as Pane) ? (tab as Pane) : 'threads';
}
