// What a Linux desktop lacks, said in Settings (docs/BUILD.md, "Linux"; the shell asks the session's bus).
import type { LinuxDesktop } from '../../shell/types';
import { APP } from '../../app-name.svelte';

export const WLX = {
  noNotices: 'This desktop shows no notifications, so what needs you waits in the Inbox.',
  get noKeys() {
    return `This desktop's notifications have no keys. A request's Allow once and Deny wait in ${APP.name}.`;
  },
  // When the window closes, and Start at login, on a desktop that shows no tray icons (a plain GNOME).
  keepRunning: 'Keep running',
  get keepRunningText() {
    return `Agents keep working and ${APP.name} tells you when one needs you. This desktop shows no tray icons. Open ${APP.name} from your apps to come back or quit.`;
  },
  get loginText() {
    return `${APP.name} starts with no window when you sign in to this computer. This desktop shows no tray icons. Open it from your apps.`;
  },
  // Pause notifications on a desktop with no tray: there is no tray's menu to point to.
  pausedText: 'No notices at all until you turn this off.',
};

/** The line under the notifications' own on Linux: none where notices come with their keys. */
export function noticesLine(d: LinuxDesktop | undefined): string {
  if (!d) return '';
  return !d.notices ? WLX.noNotices : !d.actions ? WLX.noKeys : '';
}
