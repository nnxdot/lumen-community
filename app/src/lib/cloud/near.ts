// Round 26 (Sam's 41): which of a provider's places is nearest this computer, to mark it and choose it first. Where
// this computer is comes from its time zone only (no address is asked for or sent): a city of the zone's name where
// it is known, else the zone's offset for the longitude and its region for the latitude. A place whose city isn't
// known here is never marked.
import type { CloudPlace } from '../protocol/types';

type LatLon = readonly [number, number];

/** Where the providers' places are: Hetzner's, DigitalOcean's and Azure's ids. */
const PLACES: Record<string, LatLon> = {
  // Hetzner
  fsn1: [50.48, 12.37], nbg1: [49.45, 11.08], hel1: [60.17, 24.94], ash: [39.04, -77.49], hil: [45.52, -122.99], sin: [1.35, 103.82],
  // DigitalOcean
  ams2: [52.37, 4.9], ams3: [52.37, 4.9], atl1: [33.75, -84.39], blr1: [12.97, 77.59], fra1: [50.11, 8.68], lon1: [51.51, -0.13],
  nyc1: [40.71, -74.0], nyc2: [40.71, -74.0], nyc3: [40.71, -74.0], ric1: [37.54, -77.44], sfo1: [37.77, -122.42], sfo2: [37.77, -122.42],
  sfo3: [37.77, -122.42], sgp1: [1.35, 103.82], syd1: [-33.87, 151.21], tor1: [43.65, -79.38],
  // Azure
  westeurope: [52.37, 4.9], northeurope: [53.35, -6.26], uksouth: [51.51, -0.13], ukwest: [51.48, -3.18], francecentral: [48.86, 2.35],
  germanywestcentral: [50.11, 8.68], swedencentral: [60.67, 17.14], switzerlandnorth: [47.38, 8.54], norwayeast: [59.91, 10.75],
  polandcentral: [52.23, 21.01], italynorth: [45.46, 9.19], spaincentral: [40.42, -3.7], eastus: [37.5, -78.0], eastus2: [36.7, -78.4],
  centralus: [41.6, -93.6], westus2: [47.23, -119.85], westus3: [33.45, -112.07], southcentralus: [29.42, -98.49], canadacentral: [43.65, -79.38],
  brazilsouth: [-23.55, -46.63], australiaeast: [-33.86, 151.2], southeastasia: [1.28, 103.83], eastasia: [22.27, 114.16], japaneast: [35.68, 139.77],
  koreacentral: [37.57, 126.98], centralindia: [18.58, 73.92], southafricanorth: [-25.73, 28.22], uaenorth: [25.27, 55.3], qatarcentral: [25.29, 51.53],
  israelcentral: [32.08, 34.78],
};

/** A few time zones' own cities. */
const ZONES: Record<string, LatLon> = {
  'Europe/London': [51.51, -0.13], 'Europe/Dublin': [53.35, -6.26], 'Europe/Amsterdam': [52.37, 4.9], 'Europe/Berlin': [52.52, 13.4],
  'Europe/Paris': [48.86, 2.35], 'Europe/Madrid': [40.42, -3.7], 'Europe/Rome': [41.9, 12.5], 'Europe/Stockholm': [59.33, 18.07],
  'Europe/Helsinki': [60.17, 24.94], 'Europe/Warsaw': [52.23, 21.01], 'Europe/Zurich': [47.38, 8.54], 'Europe/Oslo': [59.91, 10.75],
  'America/New_York': [40.71, -74.0], 'America/Chicago': [41.88, -87.63], 'America/Denver': [39.74, -104.99], 'America/Los_Angeles': [34.05, -118.24],
  'America/Toronto': [43.65, -79.38], 'America/Vancouver': [49.28, -123.12], 'America/Sao_Paulo': [-23.55, -46.63], 'America/Mexico_City': [19.43, -99.13],
  'Asia/Singapore': [1.35, 103.82], 'Asia/Kolkata': [22.57, 88.36], 'Asia/Tokyo': [35.68, 139.77], 'Asia/Seoul': [37.57, 126.98],
  'Asia/Hong_Kong': [22.27, 114.16], 'Asia/Shanghai': [31.23, 121.47], 'Asia/Dubai': [25.27, 55.3], 'Australia/Sydney': [-33.87, 151.21],
  'Australia/Melbourne': [-37.81, 144.96], 'Africa/Johannesburg': [-26.2, 28.05],
};
const REGION_LAT: Record<string, number> = { Europe: 50, America: 38, Asia: 25, Australia: -30, Africa: 5, Pacific: -15, Atlantic: 40, Indian: -10 };

/** Where this computer is, roughly, from its time zone and its offset from UTC in minutes (east positive). */
export function whereFrom(zone: string, offsetMin: number): LatLon | null {
  if (ZONES[zone]) return ZONES[zone];
  const region = zone.split('/')[0];
  const lat = REGION_LAT[region];
  if (lat === undefined) return null;
  return [lat, Math.max(-180, Math.min(180, (offsetMin / 60) * 15))];
}

/** This computer's place now, from the browser's time zone. */
export function here(): LatLon | null {
  try {
    return whereFrom(Intl.DateTimeFormat().resolvedOptions().timeZone ?? '', -new Date().getTimezoneOffset());
  } catch {
    return null;
  }
}

const rad = (d: number) => (d * Math.PI) / 180;
function km(a: LatLon, b: LatLon): number {
  const h = Math.sin(rad(b[0] - a[0]) / 2) ** 2 + Math.cos(rad(a[0])) * Math.cos(rad(b[0])) * Math.sin(rad(b[1] - a[1]) / 2) ** 2;
  return 12742 * Math.asin(Math.sqrt(h));
}

/** The nearest of these places by id, or null where none of them is known or where this computer is isn't. */
export function nearest(places: readonly CloudPlace[], at: LatLon | null): string | null {
  if (!at) return null;
  let best: { id: string; d: number } | null = null;
  for (const p of places) {
    const ll = PLACES[p.id];
    if (!ll) continue;
    const d = km(at, ll);
    if (!best || d < best.d) best = { id: p.id, d };
  }
  return best?.id ?? null;
}

/** A server's suggested name for a place: "lumen-ams-1", the number after the ones she has. */
export function suggestName(placeId: string, taken: readonly string[]): string {
  const short = (placeId.toLowerCase().match(/^[a-z]+/)?.[0] ?? 'cloud').slice(0, 12);
  const base = `lumen-${short}`;
  let n = 1;
  while (taken.includes(`${base}-${n}`)) n++;
  return `${base}-${n}`;
}

/** A name the providers all take: lowercase letters, numbers and dashes, a letter first, no dash last, 1 to 40. */
export const goodName = (s: string) => /^[a-z](?:[a-z0-9-]{0,38}[a-z0-9])?$/.test(s);
