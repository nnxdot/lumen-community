// r24-tailscale (Next/docs/TAILSCALE.md): the app's side of a computer's routes. The engine chooses the route
// (lumen-client's routes.rs); this reads what a route is for its row, checks one she types before it is sent, and
// moves one up or down. The same rules as the engine's, kept small.
import type { PeerRoute, RouteKind } from '../protocol/types';

/** The host of host:port (an IPv6 address in brackets, or bare). */
export function hostOf(address: string): string {
  const a = address.trim();
  if (a.startsWith('[')) return a.slice(1, a.indexOf(']') < 0 ? undefined : a.indexOf(']'));
  if ((a.match(/:/g) ?? []).length > 1) return a;
  const i = a.lastIndexOf(':');
  return i < 0 ? a : a.slice(0, i);
}

/** Tailscale's ranges: IPv4 100.64.0.0/10, IPv6 fd7a:115c:a1e0::/48; or a MagicDNS name (*.ts.net). */
export function isTailnet(host: string): boolean {
  const h = host.toLowerCase().replace(/\.$/, '');
  const v4 = h.match(/^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/);
  if (v4) return Number(v4[1]) === 100 && Number(v4[2]) >= 64 && Number(v4[2]) <= 127 && v4.slice(1).every((n) => Number(n) <= 255);
  if (h.includes(':')) return /^fd7a:115c:a1e0:/.test(h);
  return h.endsWith('.ts.net') && h.length > '.ts.net'.length;
}

/** A route's kind by its address alone. */
export const kindOf = (address: string): RouteKind => (isTailnet(hostOf(address)) ? 'tailscale' : 'network');

const PORT = 47611;
/** A route she types, as the engine will keep it (host:port, the port 47611 when none), or null when it can't be one. */
export function readRoute(text: string): string | null {
  const t = text.trim();
  if (!t || t.length > 260 || /[\s/@]/.test(t)) return null;
  const portOk = (p: string) => /^\d{1,5}$/.test(p) && Number(p) > 0 && Number(p) < 65536;
  const v6 = (h: string) => /^[0-9a-f:.]+$/i.test(h) && h.includes(':');
  if (t.startsWith('[')) {
    const m = t.match(/^\[([^\]]+)\](?::(\d+))?$/);
    if (!m || !v6(m[1])) return null;
    if (m[2] !== undefined && !portOk(m[2])) return null;
    return `[${m[1]}]:${m[2] ?? PORT}`;
  }
  if ((t.match(/:/g) ?? []).length > 1) return v6(t) ? `[${t}]:${PORT}` : null;
  const i = t.lastIndexOf(':');
  const host = (i < 0 ? t : t.slice(0, i)).replace(/\.$/, '');
  const port = i < 0 ? String(PORT) : t.slice(i + 1);
  if (!portOk(port) || !host) return null;
  const label = /^(?!-)[a-z0-9-]{1,63}$/i;
  if (!host.split('.').every((l) => label.test(l))) return null;
  return `${host.toLowerCase()}:${port}`;
}

/** The routes as addresses, one moved by `by` (−1 up, +1 down); unchanged at an end. */
export function moved(routes: PeerRoute[], at: number, by: -1 | 1): string[] {
  const list = routes.map((r) => r.address);
  const to = at + by;
  if (at < 0 || at >= list.length || to < 0 || to >= list.length) return list;
  [list[at], list[to]] = [list[to], list[at]];
  return list;
}

/** The routes with one she typed added at the end (null when it can't be read or is there already). */
export function withAdded(routes: PeerRoute[], text: string): string[] | null {
  const r = readRoute(text);
  if (!r || routes.some((x) => x.address.toLowerCase() === r)) return null;
  return [...routes.map((x) => x.address), r];
}

/** The routes without one. */
export const without = (routes: PeerRoute[], address: string) => routes.map((r) => r.address).filter((a) => a !== address);
