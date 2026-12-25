// Which way a phone reached its computer (REMOTE.md "Which way a phone reached it"): the shell says it on the
// engine's channel as `{"route": …}` each time it connects; the Machines page reads it. Null on a computer, and
// on a phone until it is said.
export type Route = 'network' | 'tailscale' | 'relay';
export const reached = $state<{ route: Route | null }>({ route: null });
