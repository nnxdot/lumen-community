// r24-tailscale (Next/docs/TAILSCALE.md): the words of the Tailscale row, a computer's routes, where the relay stops
// and the route a phone or computer is reached by. The same rules as words.ts: plain, short, the app's own voice.
import type { PeerRoute, RelayStage, RouteKind } from '../protocol/types';

export const WTS = {
  tailscale: 'Tailscale',
  // the row's line under its name
  tsOn: (name: string | undefined, address: string | undefined) => [name, address].filter(Boolean).join(' · '),
  tsUnused: 'On here. Your devices aren’t told to use it.',
  tsStopped: 'Tailscale is off on this computer. Turn it on there to use it.',
  tsNone: 'Not on this computer. With Tailscale on both, your devices reach it with no relay.',
  tsAdapter: 'Seen by its network adapter.',
  tsExit: (name?: string) => (name ? `Exit node ${name} is on.` : 'An exit node is on.'),

  // a computer's routes
  routes: 'Routes',
  routesOf: (name: string) => `Routes to ${name}`,
  routesLead: 'Tried in this order. The relay comes after them.',
  kind: { network: 'Same network', tailscale: 'Tailscale', added: 'Added', relay: 'Relay' } as Record<RouteKind, string>,
  inUse: 'In use',
  moveUp: (a: string) => `Move ${a} up`,
  moveDown: (a: string) => `Move ${a} down`,
  removeRoute: (a: string) => `Remove ${a}`,
  addRoute: 'Add a route',
  addLabel: 'An address or Tailscale name',
  addPlaceholder: 'workpc.tail1234.ts.net',
  addBad: 'That isn’t an address. Try a name like workpc.tail1234.ts.net or 100.101.7.9, with :port if it isn’t 47611.',
  add: 'Add',
  savedOrder: 'Always in this order',
  savedOrderLine: 'Off: whichever answers first, a direct route before the relay.',
  noRoutes: 'It hasn’t said where it can be reached yet.',
  relayLast: 'Then the relay',

  // the route in use, on a card and on Machines
  via: { network: 'on the same network', tailscale: 'over Tailscale', added: 'by a route you added', relay: 'through the relay' } as Record<RouteKind, string>,
  throughOver: (name: string, kind: RouteKind) => `through ${name}, ${kind === 'tailscale' ? 'over Tailscale' : kind === 'relay' ? 'through the relay' : kind === 'added' ? 'by a route you added' : 'on its network'}`,

  // where the relay stops (RelayRoute)
  stage: {
    name: "The relay's name didn't resolve on this computer.",
    connect: 'Nothing answered at the relay from this computer.',
    secure: "The relay's secure connection failed on this computer.",
    relay: 'The relay answered but refused this computer.',
    answer: 'The relay didn’t answer in time.',
  } as Record<RelayStage, string>,
  hintExit: (name?: string) => (name ? `Tailscale exit node ${name} is on, so this computer reaches the relay through it.` : 'A Tailscale exit node is on, so this computer reaches the relay through it.'),
  fixExit: 'Turn the exit node off in Tailscale, or let that network reach the relay.',
  hintVpn: 'A VPN or firewall on this computer may be stopping it.',
  // r24 merge: no relay, Tailscale in use (RelayRoute)
  awayOverTs: 'No relay is set. Your devices on Tailscale reach it from anywhere; others only on this network.',
};

/** A route's short label for a row: the address without the default port. */
export const routeLabel = (r: Pick<PeerRoute, 'address'>) => r.address.replace(/:47611$/, '');
