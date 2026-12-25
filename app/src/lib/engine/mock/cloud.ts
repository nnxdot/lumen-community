// Cloud in the MockEngine (docs/CLOUD.md): cloud.get, .token, .offers, .create, .power, .delete, .forget and
// machine.upkeep / machine.restart. Loaded the first time one is called. It behaves as lumen-engine does against a
// provider whose lists are as long as Hetzner's and DigitalOcean's real ones (24 server types in six places; about 150
// sizes in 13 regions): three sizes offered, the cheapest of 2·4, 4·8 and 8·16, the middle one suggested. A token
// beginning "bad" is refused; a token is never sent back. A server goes asked → making → setting up → joined on
// timers, unless a scene holds it, and says each step of its setting up as a real one reports them (setup: downloaded,
// checked, installed, started, joined, ready, with log lines). `MockEngine.cloudSeed(scene)` (for the checkers and the
// pictures) sets a scene: empty, hetzner, both, many, worst, norelay, nokeystore, notbuilt, hold, setup (one on its
// way, one late at joining, one stopped at checking), stuck (Sam's: nothing heard 12 minutes on).
import * as P from '../../protocol/types';
import { EngineError } from '../../protocol/types';
import type { World } from './world';

type CloudW = World & { cloud?: P.CloudState; cloudTokens?: Map<P.CloudProvider, string>; cloudHold?: boolean; machineUpkeep?: P.MachineUpkeep };
interface Inside {
  w: CloudW;
  emit<E extends P.EventName>(event: E, data: P.Events[E]): void;
  now(): number;
  later(fn: () => void, ms: number): unknown;
}
const clone = <T>(v: T): T => JSON.parse(JSON.stringify(v));
const NAMES = { hetzner: 'Hetzner', digitalocean: 'DigitalOcean', azure: 'Azure' } as const;

/** Azure (r17): a subscription's real list of physical regions is about sixty; thirty here, Europe first. */
const AZ_PLACES: P.CloudPlace[] = [
  ['westeurope', 'West Europe'], ['eastus', 'East US'], ['northeurope', 'North Europe'], ['uksouth', 'UK South'],
  ['francecentral', 'France Central'], ['germanywestcentral', 'Germany West Central'], ['swedencentral', 'Sweden Central'],
  ['switzerlandnorth', 'Switzerland North'], ['norwayeast', 'Norway East'], ['polandcentral', 'Poland Central'], ['italynorth', 'Italy North'],
  ['spaincentral', 'Spain Central'], ['ukwest', 'UK West'], ['eastus2', 'East US 2'], ['centralus', 'Central US'], ['westus2', 'West US 2'],
  ['westus3', 'West US 3'], ['southcentralus', 'South Central US'], ['canadacentral', 'Canada Central'], ['brazilsouth', 'Brazil South'],
  ['australiaeast', 'Australia East'], ['southeastasia', 'Southeast Asia'], ['eastasia', 'East Asia'], ['japaneast', 'Japan East'],
  ['koreacentral', 'Korea Central'], ['centralindia', 'Central India'], ['southafricanorth', 'South Africa North'], ['uaenorth', 'UAE North'],
  ['qatarcentral', 'Qatar Central'], ['israelcentral', 'Israel Central'],
].map(([id, name]) => ({ id, name }));
/** Azure's sizes differ by place and are priced from its public list in US dollars, the disk and address added. */
function azOffers(place?: string): P.CloudOffers {
  const r = AZ_PLACES.find((x) => x.id === place)?.id ?? AZ_PLACES[0].id;
  const dear = r.includes('us') ? 1 : 1.12;
  const z = (id: string, cpus: number, memoryGb: number, hourly: number, suggested = false): P.CloudSize => ({
    id, cpus, memoryGb, diskGb: 30, monthly: { amount: Math.round((hourly * dear * 730 + 2.4 + 3.65) * 100) / 100, currency: 'USD' }, places: [r], ...(suggested ? { suggested: true } : {}),
  });
  return { provider: 'azure', sizes: [z('Standard_B2ls_v2', 2, 4, 0.0378), z('Standard_B4ls_v2', 4, 8, 0.0756, true), z('Standard_B8ls_v2', 8, 16, 0.1512)], places: AZ_PLACES };
}
/** Azure's sign-in as the mock has it: who, the subscriptions it sees, the one chosen. */
type Az = { account: string; subs: P.CloudSubscription[]; chosen?: string; personal?: boolean };
let az: Az | null = null;
const AZ_SUBS: P.CloudSubscription[] = [
  { id: '0f4c2d1e-8a8b-4c39-9b1f-2a7c5e6d9f10', name: 'Pay-As-You-Go' },
  { id: '5d0a9e3b-77c4-4b0e-a1f8-c3e2b9d40a62', name: 'Visual Studio Enterprise Subscription – MPN' },
  { id: '7b1e0c55-1d2a-4f6e-8c3b-5a9d0e2f4b71', name: 'Free Trial', why: 'Disabled: its credit ran out, it reached its spending limit, or its bill is past due. Turn it on again in the Azure portal.' },
];
function azShow(s: P.CloudState) {
  const x = s.providers.find((y) => y.provider === 'azure');
  if (!x) return;
  x.token = !!az?.chosen;
  delete x.subscriptions;
  delete x.account;
  if (!az) return;
  const sub = az.subs.find((y) => y.id === az!.chosen);
  x.account = [az.account, sub?.name].filter(Boolean).join(' · ');
  if (!az.chosen && !az.personal) x.subscriptions = clone(az.subs);
  if (az.personal && !az.chosen) x.problem = 'You signed in with a personal Microsoft account, which reaches Azure through a directory of its own. Sign in to it with its Tenant ID (Azure portal → Microsoft Entra ID → Overview).';
}

const HZ_PLACES: P.CloudPlace[] = [
  { id: 'ash', name: 'Ashburn, VA, US' },
  { id: 'fsn1', name: 'Falkenstein, DE' },
  { id: 'hel1', name: 'Helsinki, FI' },
  { id: 'hil', name: 'Hillsboro, OR, US' },
  { id: 'nbg1', name: 'Nuremberg, DE' },
  { id: 'sin', name: 'Singapore, SG' },
];
const DO_PLACES: P.CloudPlace[] = ([
  { id: 'atl1', name: 'Atlanta 1' },
  { id: 'ams3', name: 'Amsterdam 3' },
  { id: 'blr1', name: 'Bangalore 1' },
  { id: 'fra1', name: 'Frankfurt 1' },
  { id: 'lon1', name: 'London 1' },
  { id: 'nyc1', name: 'New York 1' },
  { id: 'nyc3', name: 'New York 3' },
  { id: 'ric1', name: 'Richmond 1' },
  { id: 'sfo2', name: 'San Francisco 2' },
  { id: 'sfo3', name: 'San Francisco 3' },
  { id: 'sgp1', name: 'Singapore 1' },
  { id: 'syd1', name: 'Sydney 1' },
  { id: 'tor1', name: 'Toronto 1' },
] as P.CloudPlace[]).sort((a, b) => a.name.localeCompare(b.name));

/** Hetzner's list: shared x86, dedicated and Arm types, some deprecated (left out), each in every place. */
function hzAll(): (P.CloudSize & { arm?: boolean; old?: boolean })[] {
  const t = (id: string, cpus: number, memoryGb: number, diskGb: number, amount: number, extra: { arm?: boolean; old?: boolean } = {}) => ({
    id, cpus, memoryGb, diskGb, monthly: { amount, currency: 'EUR' }, places: HZ_PLACES.map((x) => x.id), ...extra,
  });
  return [
    t('cx22', 2, 4, 40, 3.79, { old: true }), t('cx23', 2, 4, 40, 4.99), t('cx32', 4, 8, 80, 6.8, { old: true }), t('cx33', 4, 8, 80, 8.09),
    t('cx43', 8, 16, 160, 15.99), t('cx53', 16, 32, 320, 31.99), t('cpx11', 2, 2, 40, 5.18), t('cpx21', 3, 4, 80, 9.4), t('cpx22', 2, 4, 80, 7.99),
    t('cpx31', 4, 8, 160, 16.9), t('cpx32', 4, 8, 160, 13.99), t('cpx41', 8, 16, 240, 31.1), t('cpx42', 8, 16, 320, 25.99), t('cpx51', 16, 32, 360, 64.9),
    t('ccx13', 2, 8, 80, 14.86), t('ccx23', 4, 16, 160, 29.14), t('ccx33', 8, 32, 240, 57.7), t('ccx43', 16, 64, 360, 114.82), t('ccx53', 32, 128, 600, 229.06),
    t('ccx63', 48, 192, 960, 343.3), t('cax11', 2, 4, 40, 3.95, { arm: true }), t('cax21', 4, 8, 80, 6.49, { arm: true }), t('cax31', 8, 16, 160, 12.49, { arm: true }),
    t('cax41', 16, 32, 320, 24.49, { arm: true }),
  ];
}
/** DigitalOcean's: about 150 sizes, one cheap one not available. */
function doAll(): (P.CloudSize & { off?: boolean })[] {
  const out: (P.CloudSize & { off?: boolean })[] = [];
  const places = DO_PLACES.map((x) => x.id);
  const z = (id: string, cpus: number, gb: number, amount: number, off = false) => out.push({ id, cpus, memoryGb: gb, diskGb: 25 * gb, monthly: { amount, currency: 'USD' }, places, off });
  z('s-2vcpu-4gb-cheap', 2, 4, 10, true);
  for (const [c, m] of [[1, 1], [1, 2], [2, 2], [2, 4], [4, 8], [8, 16]]) {
    z(`s-${c}vcpu-${m}gb`, c, m, m * 6);
    z(`s-${c}vcpu-${m}gb-amd`, c, m, m * 6 + 4);
    z(`s-${c}vcpu-${m}gb-intel`, c, m, m * 6 + 4);
  }
  for (const f of ['c', 'c2', 'g', 'gd', 'm', 'm3', 'm6', 'so', 'so1_5'])
    for (const [c, m] of [[2, 4], [4, 8], [8, 16], [16, 32], [32, 64], [2, 8], [4, 16], [8, 32], [16, 64], [32, 128], [48, 192], [2, 16], [4, 32], [8, 64], [16, 128]])
      z(`${f}-${c}vcpu-${m}gb`, c, m, m * 10.5 + c);
  return out;
}
function offered(all: P.CloudSize[]): P.CloudSize[] {
  const out: P.CloudSize[] = [];
  ([[2, 4], [4, 8], [8, 16]] as const).forEach(([c, m], i) => {
    const best = all.filter((z) => z.cpus === c && z.memoryGb === m).sort((a, b) => (a.monthly?.amount ?? 1e9) - (b.monthly?.amount ?? 1e9))[0];
    if (best) out.push({ id: best.id, cpus: best.cpus, memoryGb: best.memoryGb, diskGb: best.diskGb, monthly: best.monthly, places: best.places, ...(i === 1 ? { suggested: true } : {}) });
  });
  return out;
}
function offersOf(p: P.CloudProvider, place?: string): P.CloudOffers {
  if (p === 'azure') return azOffers(place);
  if (p === 'hetzner') return { provider: p, sizes: offered(hzAll().filter((z) => !z.arm && !z.old)), places: HZ_PLACES };
  return { provider: p, sizes: offered(doAll().filter((z) => !z.off)), places: DO_PLACES };
}

let n = 0;
const name = () => `lumen-${['k7m2qp', 'a8x4wd', 'r3t9vn', 'e6h2jc', 'z5b8ny', 'q2w7fm'][n++ % 6]}`;

function state(m: Inside): P.CloudState {
  m.w.cloud ??= { ready: 'yes', relay: true, providers: [{ provider: 'hetzner', token: false }, { provider: 'digitalocean', token: false }, { provider: 'azure', token: false }], servers: [], others: [] };
  return m.w.cloud;
}
function said(m: Inside) {
  m.emit('cloud', { cloud: clone(state(m)) });
}
function server(m: Inside, p: P.CloudProvider, sizeId: string, placeId: string, stage: P.CloudServer['stage'], extra: Partial<P.CloudServer> = {}): P.CloudServer {
  const o = offersOf(p, placeId);
  const size = o.sizes.find((z) => z.id === sizeId) ?? o.sizes[1];
  const place = o.places.find((x) => x.id === placeId) ?? o.places[0];
  const now = m.now();
  return { id: `c_${Math.random().toString(36).slice(2, 8)}`, provider: p, name: name(), size, place, askedAt: now - 60_000, stage, ...extra };
}

export function seed(m: Inside, scene: string) {
  const s = state(m);
  m.w.cloudTokens ??= new Map();
  m.w.cloudHold = scene === 'hold';
  s.ready = scene === 'notbuilt' ? 'not-built' : scene === 'nokeystore' ? 'no-keystore' : 'yes';
  s.relay = scene !== 'norelay';
  s.servers = [];
  s.others = [];
  s.machines = [];
  m.w.cloudTokens.clear();
  if (['hetzner', 'both', 'many', 'worst', 'norelay', 'live'].includes(scene)) m.w.cloudTokens.set('hetzner', 'hz-seeded-token');
  if (['both', 'many', 'worst'].includes(scene)) m.w.cloudTokens.set('digitalocean', 'do-seeded-token');
  // Azure: signed in with one subscription chosen (azure, many), two to choose from (azure-choose), a personal account (azure-personal).
  az = ['azure', 'many'].includes(scene) ? { account: 'sam@example.com', subs: clone(AZ_SUBS), chosen: AZ_SUBS[0].id }
    : scene === 'azure-choose' ? { account: 'sam@example.com', subs: clone(AZ_SUBS) }
    : scene === 'azure-personal' ? { account: 'alex@example.org', subs: [], personal: true } : null;
  const now = m.now();
  if (scene === 'many' || scene === 'worst') {
    s.servers.push(server(m, 'hetzner', 'cx33', 'fsn1', 'joined', { power: 'on', joinedAt: now - 3 * 86400_000, member: 's_c1', machineId: 'm_c1', runningAt: now - 3 * 86400_000 }));
    s.servers.push(server(m, 'digitalocean', 's-4vcpu-8gb', 'sfo3', 'joined', { power: 'off', member: 's_c2', machineId: 'm_c2' }));
    s.servers.push(server(m, 'hetzner', 'cx43', 'hil', 'setting-up', { power: 'on', runningAt: now - 2 * 60_000, setup: setupAt(now, 2, { into: 30_000 }) }));
  }
  if (scene === 'setup' || scene === 'stuck') {
    m.w.cloudTokens.set('digitalocean', 'do-seeded-token');
    m.w.cloudHold = true;
  }
  if (scene === 'setup') {
    s.servers.push(server(m, 'digitalocean', 's-2vcpu-4gb', 'blr1', 'setting-up', { power: 'on', runningAt: now - 3 * 60_000, setup: setupAt(now, 2, { into: 45_000 }) }));
    const last = 'lumen-engine: joining: the relay: the host is not connected; trying again in 160 s';
    const late = setupAt(now, 4, { each: 30_000, into: 11 * 60_000, state: 'late', why: 'It has been trying to join your devices for 10 minutes.', log: lateLog(last) });
    s.servers.push(server(m, 'digitalocean', 's-2vcpu-4gb', 'blr1', 'setting-up', { power: 'on', runningAt: now - 14 * 60_000, setup: late, problem: `It has been trying to join your devices for 10 minutes. Its last word: “${last}”` }));
    const why = "lumen-cloud: the set-up script's signature does not check out, so it is not run";
    s.servers.push(server(m, 'hetzner', 'cx23', 'nbg1', 'failed', { power: 'on', runningAt: now - 5 * 60_000, setup: setupAt(now, 1, { state: 'failed', why, log: [...LOG.downloaded, why] }), problem: `It stopped at “Checked”: ${why}` }));
  }
  if (scene === 'stuck') {
    const st = setupAt(now, 0, { into: 12 * 60_000, state: 'late', why: "Stuck before its first report: nothing from it has reached this computer in 8 minutes since DigitalOcean started it. A new server reports before it downloads anything, so it either can't reach your relay (relay-next.nnx.fyi) or couldn't start its set-up. Nothing at all has come to this computer through the relay since then.", log: [] });
    delete st.heardAt;
    delete st.script;
    delete st.engineBuild;
    s.servers.push(server(m, 'digitalocean', 's-2vcpu-4gb', 'blr1', 'setting-up', { power: 'on', runningAt: now - 12 * 60_000, setup: st, problem: st.steps[0].why }));
    s.servers[0].name = 'lumen-d7vpyt';
  }
  if (scene === 'worst') {
    s.servers.push(server(m, 'digitalocean', 's-2vcpu-4gb', 'blr1', 'failed', { problem: "Nothing was made. Your DigitalOcean firewall allow-everything-from-the-office-network applies to the tag lumen-next-cloud and lets traffic in. Lumen makes nothing it would open: take the tag off that firewall, then try again." }));
    s.servers.push(server(m, 'hetzner', 'cx23', 'sin', 'gone', { problem: 'Hetzner no longer has it.' }));
    s.servers.push(server(m, 'hetzner', 'cx33', 'nbg1', 'joined', { power: 'stopping', busy: 'off', member: 's_c3' }));
    s.others = [
      { provider: 'hetzner', providerId: '61000001', name: 'lumen-old111', size: 'cx23', place: 'Nuremberg, DE', createdAt: now - 40 * 86400_000 },
      { provider: 'digitalocean', providerId: '480012', name: 'lumen-made-on-her-other-computer-with-a-long-name', size: 's-2vcpu-4gb', place: 'San Francisco 3' },
    ];
  }
  if (!s.providers.some((x) => x.provider === 'azure')) s.providers.push({ provider: 'azure', token: false });
  for (const p of s.providers) {
    p.token = m.w.cloudTokens.has(p.provider);
    delete p.problem;
    delete p.signingIn;
  }
  azShow(s);
  if (scene === 'azure' || scene === 'many') s.servers.push(server(m, 'azure', 'Standard_B4ls_v2', 'westeurope', 'joined', { power: 'on', joinedAt: now - 86400_000, member: 's_az1', machineId: 'm_az1', runningAt: now - 86400_000 }));
  if (scene === 'worst') s.providers[1].problem = 'DigitalOcean no longer takes the token. Give a new one.';
  if (scene === 'mine' || scene === 'mine-worst' || scene === 'mine-fail' || scene === 'mine-hold') seedMine(m, s, scene === 'mine-worst');
  mineFail = scene === 'mine-fail';
  if (scene === 'mine-hold') m.w.cloudHold = true;
  said(m);
}

// ---------------------------------------------------------------------------------------------------------------
// Round 22: her own machines (CLOUD.md, "Her own machines")

const CONSOLE: Record<P.CloudProvider, (id: string) => string> = {
  hetzner: () => 'https://console.hetzner.cloud/projects',
  digitalocean: (id) => `https://cloud.digitalocean.com/droplets/${id}/terminal/ui/`,
  azure: (id) => `https://portal.azure.com/#resource${id}/serialConsole`,
};

function mine(p: P.CloudProvider, providerId: string, name: string, extra: Partial<P.CloudMachine> = {}): P.CloudMachine {
  const ways: P.CloudWay[] = p === 'azure' ? ['run-command', 'ssh', 'command'] : ['ssh', 'command'];
  return { provider: p, providerId, name, power: 'on', os: 'linux', ways, console: CONSOLE[p](providerId), ...extra };
}

function seedMine(m: Inside, s: P.CloudState, worst: boolean) {
  m.w.cloudTokens!.set('hetzner', 'hz-seeded-token');
  m.w.cloudTokens!.set('digitalocean', 'do-seeded-token');
  az = { account: 'sam@example.com', subs: clone(AZ_SUBS), chosen: AZ_SUBS[0].id };
  for (const p of s.providers) p.token = true;
  azShow(s);
  const now = m.now();
  const azId = (g: string, n: string) => `/subscriptions/${AZ_SUBS[0].id}/resourceGroups/${g}/providers/Microsoft.Compute/virtualMachines/${n}`;
  s.servers.push(server(m, 'hetzner', 'cx33', 'fsn1', 'joined', { power: 'on', joinedAt: now - 2 * 86400_000, member: 's_c1', machineId: 'm_c1', runningAt: now - 2 * 86400_000 }));
  s.servers.push({
    id: 'c_mine1', provider: 'hetzner', name: 'build-box', size: { id: 'cx32', cpus: 4, memoryGb: 8, diskGb: 0, monthly: { amount: 7.05, currency: 'EUR' } },
    place: { id: 'Helsinki, FI', name: 'Helsinki, FI' }, askedAt: now - 86400_000, runningAt: now - 86400_000, joinedAt: now - 86400_000 + 90_000,
    stage: 'joined', power: 'on', member: 's_bb', machineId: 'm_bb', existing: true, way: 'ssh',
  });
  s.machines = [
    mine('hetzner', '1001', 'web-1', { place: 'Falkenstein, DE', size: 'cx22', cpus: 2, memoryGb: 4, monthly: { amount: 4.59, currency: 'EUR' }, system: 'Ubuntu 24.04', address: '203.0.113.7' }),
    mine('hetzner', '1002', 'arm-box', { place: 'Nuremberg, DE', size: 'cax21', cpus: 4, memoryGb: 8, monthly: { amount: 7.13, currency: 'EUR' }, system: 'Debian 12', address: '203.0.113.8', ways: [], why: 'Lumen sets up x86 machines only for now, and this one is Arm.' }),
    mine('digitalocean', '412339901', 'blog', { place: 'Amsterdam 3', size: 's-1vcpu-2gb', cpus: 1, memoryGb: 2, monthly: { amount: 12, currency: 'USD' }, system: 'Ubuntu 24.04 (LTS) x64', address: '198.51.100.20' }),
    mine('digitalocean', '412339902', 'old-wiki', { place: 'New York 1', size: 's-1vcpu-1gb', cpus: 1, memoryGb: 1, monthly: { amount: 6, currency: 'USD' }, power: 'off', system: 'Debian 11 x64', address: '198.51.100.21', ways: [], why: "It's switched off. Switch it on at DigitalOcean first." }),
    mine('digitalocean', '412339903', 'workpc-mirror', { place: 'Frankfurt 1', size: 's-2vcpu-4gb', cpus: 2, memoryGb: 4, monthly: { amount: 24, currency: 'USD' }, system: 'Ubuntu 22.04 (LTS) x64', address: '198.51.100.22', member: 's_cm', ways: [] }),
    mine('azure', azId('rg-web', 'az-web'), 'az-web', { place: 'westeurope', size: 'Standard_B2s', system: 'ubuntu-24_04-lts server' }),
    mine('azure', azId('rg-ci', 'win-ci'), 'win-ci', { place: 'westeurope', size: 'Standard_D4s_v5', os: 'windows', system: 'WindowsServer 2022-datacenter', ways: [], why: 'Lumen sets up Linux machines only, and this one runs Windows.' }),
  ];
  if (worst) {
    s.machines.push(
      mine('hetzner', '1009', 'a-very-long-machine-name-that-someone-typed-once-for-the-staging-cluster-in-helsinki', { place: 'Helsinki, FI', size: 'ccx63', cpus: 48, memoryGb: 192, monthly: { amount: 1234.56, currency: 'EUR' }, system: 'Rocky Linux 9', address: '2001:db8:1234:5678::1' }),
      mine('digitalocean', '412339999', 'x', {}),
    );
  }
}

let hostKeys = 0;
/** The scene `mine-fail`: the next set-up over SSH stops as a real one does when the machine refuses the key. */
let mineFail = false;
function setUp(m: Inside, s: P.CloudState, p: Record<string, unknown>): { server: P.CloudServer; command?: string; until?: number } {
  const ms = s.machines ?? [];
  const x = ms.find((y) => y.provider === p.provider && y.providerId === p.providerId);
  if (!x) throw new EngineError('not-found', `${NAMES[p.provider as P.CloudProvider]} has no such machine in this account.`);
  if (x.why) throw new EngineError('bad-request', x.why);
  if (x.member) throw new EngineError('conflict', `Lumen is already on ${x.name}: it's one of your computers.`);
  if (!s.relay) throw new EngineError('unavailable', "A cloud server reaches your devices through a relay. Lumen's relay comes with Lumen Pro, or set your own in Devices.");
  const way = p.way as P.CloudWay;
  if (way === 'ssh' && !p.hostKey) throw new EngineError('bad-request', 'Read its host key first, and accept it.');
  const now = m.now();
  const srv: P.CloudServer = {
    id: `c_${Math.random().toString(36).slice(2, 8)}`, provider: x.provider, name: x.name,
    size: { id: x.size ?? '', cpus: x.cpus ?? 0, memoryGb: x.memoryGb ?? 0, diskGb: 0, ...(x.monthly ? { monthly: x.monthly } : {}) },
    place: { id: x.place ?? '', name: x.place ?? '' }, askedAt: now, runningAt: now, stage: 'setting-up', power: x.power, existing: true, way,
    ...(way === 'command' ? {} : { setup: setupAt(now, 0, { into: 1000, log: [] }) }),
  };
  s.servers = s.servers.filter((y) => !(y.existing && y.name === x.name && y.stage !== 'joined'));
  s.servers.push(srv);
  s.machines = ms.filter((y) => y !== x);
  said(m);
  const steps: P.CloudStepId[] = ['downloaded', 'checked', 'installed', 'started'];
  if (mineFail) {
    m.later(() => {
      srv.stage = 'failed';
      srv.problem = `root@${x.address ?? x.name} didn't take this computer's SSH keys. Add your key to the SSH agent (ssh-add), or paste the command into its console instead.`;
      srv.setup!.steps[0].state = 'failed';
      srv.setup!.log = [`root@${x.address}: Permission denied (publickey).`];
      said(m);
    }, 900);
    return { server: clone(srv) };
  }
  if (way !== 'command' && !m.w.cloudHold) {
    steps.forEach((id, i) => m.later(() => { stepDone(srv, id, m.now()); srv.setup!.log = [...(srv.setup!.log ?? []), `lumen-step: ${id} done`]; said(m); }, 700 * (i + 1)));
  }
  if (!m.w.cloudHold) {
    m.later(() => {
      srv.stage = 'joined';
      srv.joinedAt = m.now();
      srv.member = `s_${srv.id}`;
      srv.machineId = `m_${srv.id}`;
      if (srv.setup) { stepDone(srv, 'joined', m.now()); stepDone(srv, 'ready', m.now()); }
      said(m);
    }, way === 'command' ? 6000 : 4000);
  }
  if (way !== 'command') return { server: clone(srv) };
  const given = 'eyJ2IjoxLCJuYW1lIjoid2ViLTEiLCJmaW5nZXJwcmludCI6IjNxV2o5VjJfQmVhOGc3RDNmMWh1aW1ScHpNeXd0TkVwaVlNNUFfWFdrVlEiLCJyZWxheSI6eyJhZGRyZXNzIjoid3NzOi8vcmVsYXktbmV4dC5ubnguZnlpIiwiaG9zdElkIjoiYTNmOWsydjdtcTRwOHg1ejJjNnI5dDFiNW4zaDd3MGQifSwiY29kZSI6IlhLN0QyUU1OUDRIOFRWV1JCSjZaQ0YzTEc1IiwiZW5naW5lIjoiNGU4ZGQ2NTJhOTE5YmE4ZDgyOWE1YmQ1YmZkZGQ1MzAyMDVkZTdhY2I3YjY2MmZiNTI3YjdlYWQ1ZTZkMWUwNSJ9';
  const command = `sh -c 'f=$(mktemp) && curl -fsSLo "$f" "https://lumen.nnx.fyi/next/cloud/lumen-server.sh" && echo "9b1f0c4e7a2d8b6f3e5c1a9d7b2f4e8c6a0d3b5f7e9c1a2b4d6f8e0a2c4b6d8f  $f" | sha256sum -c --quiet - && echo ${given} | $([ "$(id -u)" = 0 ] || echo sudo) sh "$f" --existing -; r=$?; rm -f "$f"; exit $r'`;
  return { server: clone(srv), command, until: now + 86400_000 };
}

const LIMITS: Record<P.CloudStepId, number> = { downloaded: 480, checked: 120, installed: 360, started: 120, joined: 600, ready: 180 };
const ORDER: P.CloudStepId[] = ['downloaded', 'checked', 'installed', 'started', 'joined', 'ready'];
const LOG: Record<P.CloudStepId, string[]> = {
  downloaded: ['lumen-cloud: starting the set-up', 'lumen-cloud: downloading https://lumen.nnx.fyi/next/cloud/lumen-server.sh', 'lumen-cloud: downloading https://lumen.nnx.fyi/next/cloud/lumen-server.sh.sig'],
  checked: ['lumen-cloud: the set-up script (version 2) is signed by key d3135bfe33614aa6', 'lumen-cloud: running the set-up', "The engine (build 5 for linux-x86_64) is signed by the owner's key."],
  installed: ['lumen-kvs9sv will join its owner\'s set when the engine starts.', "Lumen's engine is at /home/lumen/.local/share/LumenNext/bin/lumen-engine.", 'It runs as the systemd user service lumen-community-engine.service.'],
  started: ['It is started.', 'Set up. The engine joins its owner\'s devices by itself.', '— Lumen engine —', 'lumen-engine 0.1.0 listening on 127.0.0.1:47610 (/home/lumen/.local/share/LumenNext)'],
  joined: ["lumen-engine: lumen-kvs9sv joined its owner's set"],
  ready: [],
};
/** A late joiner's log as long as a real one gets (60 lines kept, some near the 300-character cut): the set-up's words,
 *  then the engine's journal trying again and again. */
function lateLog(last: string): string[] {
  const out = ORDER.slice(0, 4).flatMap((id) => LOG[id]);
  out.push('lumen-cloud: the set-up said: Created symlink /etc/systemd/user/default.target.wants/lumen-community-engine.service → /home/lumen/.config/systemd/user/lumen-community-engine.service; the user lumen lingers so the service starts at boot without anyone signing in');
  for (let i = 0; out.length < 59; i++)
    out.push(`lumen-engine: joining: the relay: the host is not connected; trying again in ${[10, 20, 40, 80, 160][Math.min(i, 4)]} s`);
  out.push(last);
  return out;
}
/** A setup whose steps up to `upTo` are done, each `each` ms after the one before, the next one working since `now - into`. */
function setupAt(now: number, upTo: number, opts: { each?: number; into?: number; state?: P.CloudStep['state']; why?: string; log?: string[] } = {}): P.CloudSetup {
  const each = opts.each ?? 40_000;
  const into = opts.into ?? 20_000;
  let t = now - into - each * upTo;
  const steps: P.CloudStep[] = ORDER.map((id, i) => {
    const st: P.CloudStep = { id, state: 'waiting', limitSecs: LIMITS[id] };
    if (i < upTo) {
      st.state = 'done';
      st.startedAt = t;
      st.endedAt = t += each;
    } else if (i === upTo) {
      st.state = opts.state ?? 'working';
      st.startedAt = t;
      if (opts.why) st.why = opts.why;
      if (st.state === 'failed') st.endedAt = now - 5000;
    }
    return st;
  });
  const log = opts.log ?? ORDER.slice(0, upTo + 1).flatMap((id) => LOG[id]);
  return { steps, log, heardAt: now - 4000, script: 2, engineBuild: 5 };
}
function stepDone(x: P.CloudServer, id: P.CloudStepId, at: number) {
  if (!x.setup) return;
  const i = ORDER.indexOf(id);
  for (const s of x.setup.steps.slice(0, i + 1)) if (s.state !== 'done') Object.assign(s, { state: 'done', startedAt: s.startedAt ?? at, endedAt: at });
  const next = x.setup.steps[i + 1];
  if (next && next.state === 'waiting') Object.assign(next, { state: 'working', startedAt: at });
  if (id !== 'joined' && id !== 'ready') x.setup.log = [...(x.setup.log ?? []), ...LOG[id]].slice(-60);
  x.setup.heardAt = at;
}

function find(m: Inside, id: unknown): P.CloudServer {
  const x = state(m).servers.find((s) => s.id === id);
  if (!x) throw new EngineError('not-found', 'No such server here.');
  return x;
}

/** A server asked for: asked → making → setting up (each step reported) → joined → ready, on timers. */
function make(m: Inside, pr: P.CloudProvider, sizeId: string, placeId: string, name?: string): P.CloudServer {
  const s = state(m);
  const x = server(m, pr, sizeId, placeId, 'asked');
  x.askedAt = m.now();
  if (name) x.name = name;
  s.servers.push(x);
  said(m);
  if (!m.w.cloudHold) {
    const step = (ms: number, f: () => void) => m.later(() => { if (s.servers.includes(x)) { f(); said(m); } }, ms);
    step(600, () => { x.stage = 'making'; x.power = 'starting'; });
    step(1500, () => { x.stage = 'setting-up'; x.power = 'on'; x.runningAt = m.now(); x.setup = setupAt(m.now(), 0, { into: 0, log: [] }); delete x.setup.heardAt; });
    step(2200, () => stepDone(x, 'downloaded', m.now()));
    step(2700, () => stepDone(x, 'checked', m.now()));
    step(3200, () => stepDone(x, 'installed', m.now()));
    step(3600, () => stepDone(x, 'started', m.now()));
    step(4000, () => { x.stage = 'joined'; x.joinedAt = m.now(); x.member = `s_${x.id}`; x.machineId = `m_${x.id}`; stepDone(x, 'joined', m.now()); });
    step(4500, () => stepDone(x, 'ready', m.now()));
  }
  return x;
}

export async function handle(m: Inside, method: string, p: Record<string, unknown>): Promise<unknown> {
  const s = state(m);
  m.w.cloudTokens ??= new Map();
  const tokenOf = (pr: P.CloudProvider) => m.w.cloudTokens!.get(pr);
  const needReady = () => {
    if (s.ready === 'not-built') throw new EngineError('unavailable', "Cloud isn't set up in this build.");
    if (s.ready === 'no-keystore') throw new EngineError('unavailable', 'This computer has no keystore Lumen can keep a token in.');
  };
  switch (method) {
    case 'cloud.get':
      return clone(s);
    case 'cloud.refresh':
      return clone(s);
    case 'cloud.hostKey': {
      const x = (s.machines ?? []).find((y) => y.provider === p.provider && y.providerId === p.providerId);
      if (!x) throw new EngineError('not-found', 'No such machine in this account.');
      if (x.why) throw new EngineError('bad-request', x.why);
      hostKeys++;
      return { kind: 'ED25519', fingerprint: 'SHA256:9m2bH3c3N3Zq0bq3Gc5k9pX1i8e7wQ2y4uYt6rS1aBc', address: String(p.address || x.address || ''), port: Number(p.port ?? 22) };
    }
    case 'cloud.setUp':
      return setUp(m, s, p);
    case 'cloud.token': {
      const pr = p.provider as P.CloudProvider;
      const t = String(p.token ?? '').trim();
      if (pr === 'azure') {
        if (t) throw new EngineError('bad-request', 'Azure has no token to paste: sign in with Microsoft instead.');
        if (s.servers.some((x) => x.provider === pr)) throw new EngineError('conflict', 'Delete its servers first: the sign-in is how Lumen switches them off and deletes them.');
        az = null;
        const x = s.providers.find((y) => y.provider === 'azure');
        if (x) delete x.problem;
        azShow(s);
        said(m);
        return clone(s);
      }
      if (!t) {
        if (s.servers.some((x) => x.provider === pr)) throw new EngineError('conflict', `Delete its servers first: the token is how Lumen switches them off and deletes them.`);
        m.w.cloudTokens.delete(pr);
      } else {
        needReady();
        if (!/^\S{16,200}$/.test(t)) throw new EngineError('bad-request', "That doesn't look like an API token: paste it whole, with no spaces.");
        await new Promise((r) => setTimeout(r, 250));
        if (t.startsWith('bad')) throw new EngineError('unauthorized', `${NAMES[pr]} doesn't take this token: unable to authenticate`);
        m.w.cloudTokens.set(pr, t);
        const x = s.providers.find((y) => y.provider === pr);
        if (x) delete x.problem;
      }
      for (const x of s.providers) x.token = m.w.cloudTokens.has(x.provider);
      azShow(s);
      said(m);
      return clone(s);
    }
    case 'cloud.signIn': {
      needReady();
      const x = s.providers.find((y) => y.provider === 'azure')!;
      const tenant = p.tenant ? String(p.tenant) : '';
      x.signingIn = true;
      delete x.problem;
      said(m);
      // The browser comes back: one usable subscription is chosen by itself; a directory signed in to gives one.
      m.later(() => {
        delete x.signingIn;
        az = tenant ? { account: az?.account ?? 'alex@example.org', subs: [AZ_SUBS[0]], chosen: AZ_SUBS[0].id } : az?.subs.length ? az : { account: 'sam@example.com', subs: clone(AZ_SUBS) };
        azShow(s);
        said(m);
      }, 900);
      return { address: `data:text/plain,Microsoft sign-in (the mock's)` };
    }
    case 'cloud.subscription': {
      const sub = az?.subs.find((y) => y.id === p.id);
      if (!az || !sub) throw new EngineError('bad-request', "That isn't a subscription this sign-in can see.");
      if (sub.why) throw new EngineError('bad-request', sub.why);
      az.chosen = sub.id;
      azShow(s);
      said(m);
      return clone(s);
    }
    case 'cloud.offers': {
      const pr = p.provider as P.CloudProvider;
      needReady();
      if (pr === 'azure' ? !az?.chosen : !tokenOf(pr)) throw new EngineError('not-found', pr === 'azure' ? 'Sign in with Microsoft first.' : `Give a ${NAMES[pr]} token first.`);
      await new Promise((r) => setTimeout(r, 200));
      return offersOf(pr, p.place ? String(p.place) : undefined);
    }
    case 'cloud.create': {
      needReady();
      const pr = p.provider as P.CloudProvider;
      if (pr === 'azure' ? !az?.chosen : !tokenOf(pr)) throw new EngineError('not-found', pr === 'azure' ? 'Sign in with Microsoft first.' : `Give a ${NAMES[pr]} token first.`);
      if (!s.relay) throw new EngineError('unavailable', "A cloud server reaches your devices through a relay. Lumen's relay comes with Lumen Pro, or set your own in Devices.");
      const o = offersOf(pr, String(p.place));
      const size = o.sizes.find((z) => z.id === p.size);
      if (!size) throw new EngineError('bad-request', `${NAMES[pr]} doesn't offer that size now.`);
      if (!(size.places ?? []).includes(String(p.place))) throw new EngineError('bad-request', `${NAMES[pr]} can't make that size there now.`);
      // Round 26: her name for it, as the engine checks it (CLOUD.md); absent, one of Lumen's.
      const given = typeof p.name === 'string' ? p.name.trim() : '';
      if (given && !/^[a-z](?:[a-z0-9-]{0,38}[a-z0-9])?$/.test(given)) throw new EngineError('bad-request', 'A name is lowercase letters, numbers and dashes, starts with a letter, and is at most 40 long.');
      if (given && s.servers.some((y) => y.name === given && y.stage !== 'gone')) throw new EngineError('conflict', `A server named ${given} is yours already. Give this one another name.`);
      return { server: clone(make(m, pr, size.id, String(p.place), given || undefined)) };
    }
    case 'cloud.retry': {
      const x = find(m, p.id);
      if (x.member || x.stage === 'joined') throw new EngineError('conflict', 'It has joined your devices, so there is nothing to try again.');
      s.servers = s.servers.filter((y) => y !== x);
      m.w.cloudHold = false;
      return { server: clone(make(m, x.provider, x.size.id, x.place.id)) };
    }
    case 'cloud.power': {
      const x = find(m, p.id);
      if (x.busy) throw new EngineError('conflict', "It's still changing from the last press.");
      const on = !!p.on;
      if (x.power === (on ? 'on' : 'off')) return clone(s);
      x.busy = on ? 'on' : 'off';
      x.power = on ? 'starting' : 'stopping';
      said(m);
      m.later(() => { delete x.busy; x.power = on ? 'on' : 'off'; said(m); }, 1200);
      return clone(s);
    }
    case 'cloud.delete': {
      if (p.id) {
        const x = find(m, p.id);
        if (x.existing) throw new EngineError('conflict', `Lumen didn't make ${x.name}, so it never deletes it. Forget takes it off this list; it stays at ${NAMES[x.provider]}.`);
        s.servers = s.servers.filter((y) => y !== x);
      } else {
        s.others = (s.others ?? []).filter((o) => !(o.provider === p.provider && o.providerId === p.providerId));
      }
      said(m);
      return clone(s);
    }
    case 'cloud.forget': {
      const x = find(m, p.id);
      if (!(x.existing || x.stage === 'gone' || x.stage === 'failed')) throw new EngineError('conflict', `It may still be at ${NAMES[x.provider]}, and billed: Delete it instead.`);
      s.servers = s.servers.filter((y) => y !== x);
      said(m);
      return clone(s);
    }
    case 'machine.upkeep': {
      // A cloud server of hers has the helper; this computer doesn't.
      const mine = s.servers.find((x) => x.machineId && x.machineId === p.machineId);
      if (mine) return { helper: true, needed: false, running: mine.joinedAt && m.now() - mine.joinedAt > 86400_000 ? 1 : 0 };
      return clone(m.w.machineUpkeep ?? { helper: false, needed: false, running: 0 });
    }
    case 'machine.restart': {
      if (s.servers.some((x) => x.machineId && x.machineId === p.machineId)) return {};
      const u = m.w.machineUpkeep;
      if (!u?.helper) throw new EngineError('unavailable', "This computer can't be restarted from Lumen: only a server Cloud set up has the helper for it.");
      if (u.running > Number(p.stops ?? 0)) throw new EngineError('conflict', 'More is running there now than when you looked.');
      u.restartingAt = m.now();
      return {};
    }
  }
  throw new EngineError('bad-request', method);
}
