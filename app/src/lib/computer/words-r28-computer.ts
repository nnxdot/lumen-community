// r28-computer (item 117): the words that came with Cua Driver shipping inside Lumen: which app the computer asks for
// its two permissions, what to do after turning them on, and where the driver can't work fully (Linux's sessions).
// Plain words, whole sentences (UI-RULES.md 12).
import type { ComputerLimit } from '../protocol/types';

export const W28CU = {
  /** The permissions' heading: the computer lets this app (macOS asks for the app at the top of the engine's chain). */
  permsHead: (computer: string, app: string) => `${computer} lets ${app}`,
  /** Under the rows, while one is not given yet. */
  permsHow: (app: string) => `In System Settings, turn on ${app} in the list. Then quit ${app} and open it again so the change takes hold.`,
  /** When the engine was started by another app (a terminal), so the computer asks for that one. */
  permsOther: (app: string) => `Lumen was started from ${app} this time, so this computer asks for ${app} instead of Lumen.`,
  limit: {
    noDisplay: 'Lumen is running without a desktop here, so there is no screen to see or click.',
    waylandGnome:
      'On GNOME with Wayland, Lumen can’t take pictures of other apps’ windows, so agents work from their text alone. Sign in with GNOME on Xorg to use it fully.',
    waylandKde:
      'KDE Plasma on Wayland lets Lumen click and type only in the window in front, and see a window only when KWin allows it.',
    wayland: 'On this Wayland desktop, Lumen can click and type only in the window in front.',
  } satisfies Record<ComputerLimit, string>,
};
