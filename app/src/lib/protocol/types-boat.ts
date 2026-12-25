// Round 26, lane boat (Sam's 30): the built-in add-on that shows boat (boat.dev) sandboxes. The engine's types are
// crates/lumen-proto/src/boat.rs; these must match them exactly. The state comes whole as the add-on's own `addon.say`
// (`addonId: 'boat'`, `partId: 'sandboxes'`), and from `addon.boat`. A guest never has any of it.
import type { Id, Time } from './types';

type Empty = Record<string, never>;

export const BOAT_ADDON_ID = 'boat';
export const BOAT_SAY_PART = 'sandboxes';

/** One sandbox as `boat list` gives it, with what Lumen knows of it. */
export interface BoatSandbox {
  /** boat's id, `bx_…`. */
  id: string;
  name: string;
  /** boat's own word: ready, idle, running, cloning, init, provisioning, archiving (stopping), archived (stopped),
   *  error… */
  state: string;
  /** Up or running. */
  running: boolean;
  /** small, default, large or xlarge. */
  size?: string;
  vcpu?: number;
  memoryGb?: number;
  /** Running since. */
  since?: Time;
  createdAt?: Time;
  stoppedAt?: Time;
  /** When it stops by itself; none when auto-stop is off. */
  stopsAt?: Time;
  /** A stopped one: its disk is kept at least until then. */
  keptUntil?: Time;
  /** What it has cost, in US dollars at list price, where boat says. */
  dollars?: number;
  desktop?: boolean;
  /** The threads whose agent used it, newest first. */
  threads?: Id[];
}

export interface BoatMonth {
  /** The plan's included time used this period, in dollars. */
  used: number;
  /** The plan's monthly price. */
  of?: number;
  resetsAt?: Time;
}

export interface BoatState {
  /** On as a whole. */
  on: boolean;
  /** The devices it is turned off on. */
  off?: string[];
  /** boat is on the computer. */
  found: boolean;
  readAt?: Time;
  /** boat's words when it last failed. */
  problem?: string;
  sandboxes: BoatSandbox[];
  /** thread → the sandbox its agent is in now (an id, or the name the agent gave until boat lists it). */
  threads: Record<Id, string>;
  /** thread → step → sandbox: the steps that ran inside one. */
  steps: Record<Id, Record<Id, string>>;
  /** thread → step → sandbox: the step that started or first opened it, where its card goes. */
  opens: Record<Id, Record<Id, string>>;
  month?: BoatMonth;
  plan?: { hours: number; remaining: number; resetsAt?: Time };
  walletDollars?: number;
  /** In `addon.boat`'s reply only: the caller's own device id. */
  device?: string;
}

export interface BoatMethods {
  'addon.boat.activity': { params: { id: Id; threadId: Id }; reply: { command?: string; line?: string } };
  'addon.boat': { params: Empty; reply: BoatState };
  /** Reads boat again now; the state follows as `addon.say`. */
  'addon.boat.refresh': { params: Empty; reply: Empty };
  /** Runs `boat desktop <id>` on the computer: its browser opens the desktop. */
  'addon.boat.desktop': { params: { id: string }; reply: Empty };
  /** Runs `boat stop <id>`. The app asks her first. */
  'addon.boat.stop': { params: { id: string }; reply: Empty };
}
