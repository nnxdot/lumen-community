// The seam between the UI and the app shell it runs in (Next/docs/REMOTE.md, "The seam between the UI and the
// shell"), exactly as written there. All UI code asks the shell only through this interface.

export interface Shell {
  /** What this app is. A 'client' has no engine of its own and must pair. */
  info(): Promise<{ kind: 'host' | 'client'; os: 'mac' | 'windows' | 'linux' | 'android' | 'ios';
                    deviceName: string; paired?: { machineName: string } }>;
  /** client: pair with a link from a code. Resolves when paired and connected. */
  pair(link: string): Promise<{ machineName: string }>;      // rejects with a ShellError
  /** client: forget the computer (tells it with device.leave when it can). */
  forget(): Promise<void>;
  /** client: open the camera and read a QR code. Resolves with its text, or null if closed. */
  scan(): Promise<string | null>;
  /** host: pick a folder. Resolves with its path, or null. */
  pickFolder(): Promise<string | null>;
  /** Saves text as a file the person names and places: the system's save dialog on a computer, Android's own
   *  (its document picker, Create) on a phone, a download in a browser. Resolves true when saved, false when the
   *  person closed the dialog. The page never chooses a path. */
  saveFile(name: string, text: string, mime: string): Promise<boolean>;
  /** Opens a link (http or https only) in the system's browser, never in the app's own window. */
  openLink(url: string): Promise<void>;
  /** True where files are picked and dropped by their paths (a computer's app): `pickFiles` and `onFileDrop` give
   *  paths, which go to the engine as `attachment.fromPath`, so nothing large crosses into the page. False elsewhere:
   *  the page's own file input and drop are used. */
  readonly byPath: boolean;
  /** byPath: the system's file picker, several at once. Resolves with their paths, or [] when closed. */
  pickFiles(): Promise<string[]>;
  /** byPath: files dropped on the window, by their paths, and whether a drag is over it. Returns the way to stop
   *  listening. */
  /** A file dropped on a specific list row takes priority over the focused composer. */
  onListDrop?(handle: (target: Element | null, paths?: string[]) => boolean): () => void;
  onFileDrop(drop: (paths: string[]) => void, over: (on: boolean) => void): () => void;
  /** Android shares a PNG content URI with the receiving app. */
  copyPng?(data: Uint8Array): Promise<void>;
  /** System save dialog on desktop and Android. False means the person cancelled. */
  saveBytes?(name: string, data: Uint8Array, mime: string): Promise<boolean>;
  /** Round 9, a computer's app only: opens a reply's picture or model in its own app by the path the engine gave
   *  (`thread.file`'s `path`); only a raster picture or a model that is there, never an SVG. False when refused. */
  openPicture?(path: string): Promise<boolean>;
  // NOTIFY.md
  /** The thread on screen, or null; the shell shows no notice for it and takes back the ones it showed. */
  viewing(threadId: string | null): void;
  /** A notice was tapped: open this thread (null: the Inbox). Also given once at start when a notice opened the
   *  app. Round 9 (NOTIFY.md, "Links"): `more` says a place a link or another notice opened, which the person then
   *  acts in; nothing is ever done by it. Returns the way to stop listening. */
  onOpen(open: (threadId: string | null, more?: OpenMore) => void): () => void;
  /** The shell's own settings on a computer; null on a phone and in a browser. */
  prefs(): Promise<ShellPrefs | null>;
  setPrefs(p: Partial<ShellPrefs>): Promise<ShellPrefs | null>;
  /** Round 12: the window's material went on or off (the system's transparency changed, the window came back).
   *  Absent where there is none. Returns the way to stop listening. */
  onMaterial?(f: (on: boolean) => void): () => void;
  /** Whether the system lets this app show notices ('unknown' where it cannot be read, as in a browser). */
  notifyState(): Promise<'granted' | 'denied' | 'unknown'>;
  // PUSH.md
  /** A phone's "Notify me when Lumen is closed": 'none' where there is no such thing (a computer, a browser). */
  pushState?(): Promise<PushPhoneState>;
  setPush?(on: boolean): Promise<PushPhoneState>;
  /** LIVE.md (round 23): a phone's live cards, kept by the shell; absent (or null) where there are none. */
  liveCards?(): Promise<LiveCardsPrefs | null>;
  setLiveCards?(p: LiveCardsPrefs): Promise<LiveCardsPrefs | null>;
  /** Round 9 (NOTIFY.md, "With the app closed"): Android's Stay connected and its battery nudge. Absent elsewhere. */
  stay?: StayShell;
  // PREVIEW.md: the Preview pane's forward, where the shell has one (the app on every platform). A thread's preview
  // is served at an origin of its own on this device's loopback; null where there is none.
  previewOpen?(threadId: string): Promise<PreviewOpened>;
  previewClose?(threadId: string): void;
  /** Round 15, lane visuals (part 8): the origin a reply's HTML card runs its scripts at, offline (src-tauri/src/
   *  card.rs), or null where there is none: then a card is drawn still, its scripts off. */
  cardOrigin?(): string | null;
  // REMOTE.md (round 9): the offline copy and the outbox, in the app's private folder (lumen_client::keep). Absent in a
  // browser, which keeps them in the page's own storage (src/lib/offline/keep.ts).
  keepRead?(name: 'copy' | 'outbox'): Promise<string | null>;
  keepWrite?(name: 'copy' | 'outbox', text: string): Promise<boolean>;
  keepClear?(): Promise<void>;
  // JOIN.md
  /** A phone's own account, before it has a computer, and its joining by one approval. Absent on a computer. */
  account?: PhoneAccountShell;
  /** A member phone signs its own approval of a new phone with its key (the shell's; the page never holds it).
   *  Only an approval it was given for the phone it approves: anything else is refused. Absent on a computer. */
  signApproval?(statement: unknown): Promise<string>;
  /** R20-PQ-IDS: the same approval signed with the phone's ML-DSA-65 key (`account.join.signed`'s `pqsig`); null
   *  when the phone has none. Absent on a computer and in a shell before round 20. */
  signApprovalPq?(statement: unknown): Promise<string | null>;
}
/** JOIN.md: what a phone's own account shows. */
export interface PhoneAccount {
  /** This build names Lumen's relay; false: a phone joins by a code only. */
  built: boolean;
  /** How many computers the account lists (sealed: their names come once the phone has joined). */
  computers: number;
  signedIn?: { login: string; provider: string; since: number };
  signingIn?: { userCode: string; verifyAt: string; expiresAt: number };
  join?: PhoneJoin;
  problem?: string;
}
export interface PhoneJoin {
  state: 'asking' | 'digits' | 'confirm' | 'joined' | 'failed';
  /** digits: the six to type on her other device. */
  digits?: string;
  /** confirm: the approving device's name, as it calls itself. */
  approver?: string;
  machineName?: string;
  /** failed: why ('digits', 'refused', 'ended', 'expired', 'mismatch', 'unreachable'). */
  why?: string;
  expiresAt?: number;
}
export interface PhoneAccountShell {
  get(): Promise<PhoneAccount>;
  signin(): Promise<PhoneAccount>;
  cancel(): Promise<PhoneAccount>;
  signout(): Promise<PhoneAccount>;
  join(): Promise<PhoneAccount>;
  /** The four digits from her approving device: resolves once joined and connecting; rejects with why. */
  confirm(digits: string): Promise<{ machineName: string }>;
  joinCancel(): Promise<PhoneAccount>;
  onChange(f: (a: PhoneAccount) => void): () => void;
}
/** What the pane's frame loads, and the judge's verdict when it opened. */
export interface PreviewOpened {
  url: string;
  origin: string;
  check: { state: 'none' | 'ok' | 'down' | 'refused'; url?: string; reason?: string };
}
/** What a link or a notice that is not about one thread opened (links.rs, notices.rs). */
export interface OpenMore {
  bot?: string;
  place?: 'bot' | 'thread' | 'inbox' | 'new' | 'prompt' | 'pair' | 'settings' | 'share';
  /** new: the project to start in. */
  project?: string;
  /** pair: the pairing link, in its own form; the person presses Pair. */
  link?: string;
  /** settings: the part to open, and the agent to sign in there. */
  tab?: 'account' | 'agents';
  agent?: string;
  /** A notice's Reply with no words (a Windows toast has no box): the thread's message box. */
  reply?: boolean;
}
/** Stay connected on Android (Stay.kt). Round 15: always on while the phone is paired, with no switch. paired: there is
 *  a computer to hold; running: the service holds it now; unrestricted: battery use is Unrestricted; notices: Android
 *  lets Lumen Next show notices; asked: the first-time questions (notices, battery) were asked on this phone. */
export interface StayState {
  paired: boolean;
  running: boolean;
  unrestricted: boolean;
  notices: boolean;
  asked: boolean;
}
export interface StayShell {
  state(): Promise<StayState>;
  /** The first time (round 15): Android's question for notices, then its question for battery use Unrestricted, in
   *  order; resolves with how it stands after both. */
  setup(): Promise<StayState>;
  /** Ask again: Android's own question to let Lumen Next run with battery use Unrestricted. */
  openBattery(): void;
  /** Android's page of Lumen Next's notices, where they are turned on once Android no longer asks. */
  openNotices(): void;
}
/** on, off: the person's switch. not-built: this build has no push receiver (Firebase is not set up in it). */
export type PushPhoneState = 'on' | 'off' | 'not-built' | 'none';
/** closeQuits: closing the window quits, as before round 3; off, Lumen Next keeps running in the tray.
 *  startAtLogin: the system starts it at login, in the tray with no window.
 *  accent: the person's accent colour (src/lib/accent.ts); left out where it was never chosen.
 *  effects: the working effects, off, calm or full (src/lib/effects.svelte.ts); left out where never chosen. */
export interface ShellPrefs {
  closeQuits: boolean;
  startAtLogin: boolean;
  accent?: string;
  effects?: string;
  /** The theme (polish 26): `light`, `dark` or `system`; none until chosen (read as Light). */
  theme?: string;
  /** Round 23 (lane nightstart, theme/ground.ts): the ground of the look last shown in each mode (`#rrggbb`), so the
   *  window opens in it before the page runs. Only set; never read back. */
  ground?: { light: string; dark: string; theme?: string };
  /** On Linux only: what this desktop has (docs/BUILD.md, "Linux"). */
  linux?: LinuxDesktop;
  /** Round 12 (src/lib/window/material.svelte.ts): Translucent sidebar, the setting, and whether the window's material
   *  is on now. Both only to the main window of a computer that can show it (Windows 11, a Mac); absent elsewhere. */
  translucent?: boolean;
  frosted?: boolean;
  material?: 'on' | 'off';
  /** THEMES.md, "Safe start": Shift was held as Lumen opened on this computer (read once by the shell at launch). */
  safeStart?: boolean;
}
/** A Linux desktop: a host that shows tray icons, a notification server, whether its notices carry keys. */
export interface LinuxDesktop {
  tray: boolean;
  notices: boolean;
  actions: boolean;
  session: 'wayland' | 'x11';
}
export type ShellError = 'bad-link' | 'unreachable' | 'wrong-computer' | 'code-used' | 'no-camera';

/** LIVE.md (round 23): a phone's live cards: on, and what a locked screen shows of them. */
export interface LiveCardsPrefs {
  on: boolean;
  lock: 'all' | 'project' | 'none';
}
