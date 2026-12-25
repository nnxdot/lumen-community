// The words of notifications' settings (docs/NOTIFY.md). The notices themselves are worded by the shell
// (app/src-tauri/src/words.rs), since it shows them with no page open.
import type { AlertKind } from './protocol/types';
import { APP } from './app-name.svelte';

export const WN = {
  tab: 'Notifications',
  whatHead: 'Tell me when',
  kinds: {
    request: 'An agent asks to run something',
    question: 'An agent asks a question',
    failure: 'An agent fails',
    review: 'An agent replies with changes to review',
  } satisfies Record<AlertKind, string>,
  get kindsNote() {
    return `None comes for the thread you are looking at, for a thread marked done or snoozed, or while ${APP.name} is in front.`;
  },
  everyDevice: 'The computer keeps these, so every device paired with it follows them.',
  quietHead: 'Do not disturb',
  quietOn: 'Quiet hours',
  quietText: "No notices between these times on the computer's clock.",
  from: 'From',
  to: 'To',
  sameTimes: 'The two times must differ.',
  pausedHead: 'Pause notifications',
  pausedText: "No notices at all until you turn this off. The tray's menu has the same switch.",
  closeHead: 'When the window closes',
  keepRunning: 'Keep running in the tray',
  get keepRunningText() {
    return `Agents keep working and ${APP.name} tells you when one needs you. Quit from the tray.`;
  },
  get keepRunningMac() {
    return `Agents keep working and ${APP.name} tells you when one needs you. Quit from the menu bar.`;
  },
  get quitOnClose() {
    return `Quit ${APP.name}`;
  },
  quitOnCloseText: 'Closing the window stops the engine and every agent, as quitting does.',
  loginHead: 'Start at login',
  get loginText() {
    return `${APP.name} starts in the tray when you sign in to this computer, with no window.`;
  },
  get loginTextMac() {
    return `${APP.name} starts in the menu bar when you sign in to this Mac, with no window.`;
  },
  get denied() {
    return `The system does not let ${APP.name} show notices. Turn them on in the system's settings for notifications.`;
  },
  get phoneNote() {
    return `On this phone, notices come only while ${APP.name} is running. When it is closed, or Android has stopped it, nothing arrives until you open it again. Notices from the computer when the app is closed come in a later version.`;
  },
  browserNote: 'A browser shows no notices. The app on a computer or a phone does.',
  notRead: 'This engine has no notification settings. It is older than this app.',
  saved: 'Saved.',
};
