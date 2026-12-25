// r24-tailscale (Next/docs/TAILSCALE.md): Tailscale the way T3 Code does it. This computer on a tailnet, the routes
// each computer of the set is reached by, and where the relay stops. Written by hand from the doc, as types.ts is.
import type { Time } from './types';

/** How the engine knows this computer's tailnet: Tailscale's own status, or an adapter only Tailscale makes. */
export type TailnetHow = 'app' | 'adapter';
/** What a route is: the same network, Tailscale (an address in its range or a MagicDNS name), one she typed, the relay. */
export type RouteKind = 'network' | 'tailscale' | 'added' | 'relay';
/** fastest: every direct route at once with a 500 ms head start, then the relay; saved: each in her order. */
export type RouteOrder = 'fastest' | 'saved';
/** Where a try to reach the relay stopped. */
export type RelayStage = 'name' | 'connect' | 'secure' | 'relay' | 'answer';
export type ReachHintKind = 'exit-node' | 'vpn';

export interface ExitNode {
  name?: string;
  online: boolean;
}
export interface TailnetState {
  /** Running and connected here. A stopped Tailscale's addresses are not used: `addresses` is empty while false. */
  on: boolean;
  /** Her switch: links carry this computer's Tailscale routes. */
  use: boolean;
  /** MagicDNS name, without its last dot. */
  name?: string;
  addresses: string[];
  how: TailnetHow;
  exitNode?: ExitNode;
  at: Time;
}
export interface ReachHint {
  kind: ReachHintKind;
  name?: string;
}
export interface PeerRoute {
  /** host:port. */
  address: string;
  kind: RouteKind;
  /** She typed it. */
  added?: boolean;
}
export interface RouteInUse {
  address: string;
  kind: RouteKind;
}
