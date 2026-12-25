// r27-computer (item 76, Next/docs/COMPUTER.md): using the computer, as one of Lumen's own tools. The engine's types are
// crates/lumen-proto/src/computer.rs; these must match them exactly. Written by hand, as types.ts is.
import type { Access, Id, Time } from './types';

type Empty = Record<string, never>;

/** An app no agent may use, whatever its level: by name, or its bundle id (macOS) or program name. */
export interface NeverApp {
  name: string;
  bundleId?: string;
}
/** Settings, Tools, "Use this computer", as this computer keeps it. Off until she turns it on there. */
export interface ComputerUse {
  on: boolean;
  /** A lower level for computer use only; absent: each caller's own. */
  level?: Access;
  alwaysAsk?: boolean;
  never: NeverApp[];
  /** Apps she allowed "Always" from a request. */
  alwaysApps?: string[];
}
/** What she set for one thread or one bot, over the computer's own. */
export interface ComputerOverride {
  threadId?: Id;
  botId?: Id;
  level?: Access;
  alwaysAsk?: boolean;
}
export type PermState = 'allowed' | 'notYet' | 'notNeeded';
export interface ComputerPerms {
  /** Control apps (macOS: Accessibility). */
  accessibility: PermState;
  /** See the screen (macOS: Screen Recording). */
  screen: PermState;
  /** r28-computer: the app the computer asks for both, as its settings list it ("Lumen"; "Terminal" when the engine
   * was started there). */
  asksAs?: string;
}
/** r28-computer: why Cua Driver can't work fully on this computer (Linux's sessions). */
export type ComputerLimit = 'noDisplay' | 'waylandGnome' | 'waylandKde' | 'wayland';
export type ComputerStepState = 'done' | 'now' | 'failed';
export interface ComputerStep {
  text: string;
  state: ComputerStepState;
  at: Time;
}
export interface ComputerBounds {
  x: number;
  y: number;
  width: number;
  height: number;
}
/** An agent or bot using an app now: the live card, the ring round the app, the Stop pill. */
export interface ComputerLive {
  threadId: Id;
  entryId?: Id;
  agentId: string;
  /** The agent's name, or the bot's. */
  who: string;
  botId?: Id;
  app: string;
  bounds?: ComputerBounds;
  level: Access;
  startedAt: Time;
  steps: ComputerStep[];
  /** The window as last seen, a small PNG data URL. */
  picture?: string;
  /** r29-computer (item 128): when the use ended; only in `ComputerState.done`. */
  endedAt?: Time;
}
export interface ComputerDriver {
  present: boolean;
  version?: string;
  running: boolean;
  limit?: ComputerLimit;
}
export interface ComputerState {
  use: ComputerUse;
  perms: ComputerPerms;
  driver: ComputerDriver;
  overrides?: ComputerOverride[];
  live?: ComputerLive[];
  /** r29-computer (item 128): the last use in each thread that has ended, for its card's done state. */
  done?: ComputerLive[];
}
/** `RequestPending.computer` (`tool: computer`): which app, on which computer, at which level, and what for. */
export interface ComputerAsk {
  app: string;
  computer: string;
  level: Access;
  /** The agent asks for more than its level gives. */
  more?: boolean;
  alwaysAsk?: boolean;
  why?: string;
  bot?: string;
}
export interface ComputerSetParams {
  on?: boolean;
  /** 'plan' | 'acceptEdits' | 'auto' | 'fullAccess', or '' for none. */
  level?: Access | '';
  alwaysAsk?: boolean;
  never?: NeverApp[];
  alwaysApps?: string[];
  threadId?: Id;
  botId?: Id;
}
export type ComputerPerm = 'accessibility' | 'screen';

export interface ComputerMethods {
  'computer.get': { params: Empty; reply: ComputerState };
  'computer.set': { params: ComputerSetParams; reply: ComputerState };
  'computer.stop': { params: { threadId?: Id }; reply: Empty };
  'computer.perm': { params: { which: ComputerPerm }; reply: Empty };
}
export interface ComputerEvents {
  computer: { computer: ComputerState };
}
