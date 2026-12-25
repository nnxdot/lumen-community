import type { UpdateState } from '../protocol/types';

export type Job = { key: string; version: string; minute: number | null };
export type Request = { machineId: string } & (Job | { key: string; cancel: true });
export type Queue = { jobs: Job[]; message: string };
export type Snapshot = {
  metrics: { cpu: number; total: number; used: number; free: number | null; disk: number | null; gpu: number | null };
  update: UpdateState;
  service: boolean;
  agents: {
    id: string;
    name: string;
    bot: boolean;
    version: string | null;
    latest: string | null;
    way: string | null;
    available: boolean;
  }[];
  addons: {
    available: string | null;
    id: string;
    name: string;
    version: string;
    enabled: boolean;
    held: { version: string; adds: string[] } | null;
  }[];
  schedules: { name: string; next: number | null }[];
  crashes: number;
  failed: number;
  elapsed: number;
  queue: Queue;
};

export function packages(s: Snapshot) {
  const u = s.update;
  const out = s.agents.flatMap((a) =>
    a.available && a.latest
      ? [
          {
            key: a.id,
            name: a.name,
            version: a.latest,
            info: (a.version ?? '') + ' → ' + a.latest + ' · ' + (a.way ?? 'Agent updater'),
          },
        ]
      : [],
  );
  if (u.offer && !u.error && !u.restartAsked && !['downloading', 'installing'].includes(u.phase))
    out.unshift({
      key: 'lumen',
      name: u.carrier === 'engine' ? 'Engine' : 'Lumen desktop',
      version: String(u.offer.build),
      info:
        'Build ' +
        u.build +
        ' → ' +
        u.offer.build +
        ' · ' +
        (u.carrier === 'app'
          ? 'App and engine restart together'
          : s.service
            ? 'Service restarts automatically'
            : 'Manual restart required'),
    });
  return out.filter((a) => !s.queue.jobs.some((j) => j.key === a.key));
}
export function minuteAt(time: string) {
  if (!/^([01]\d|2[0-3]):[0-5]\d$/.test(time)) throw Error('Choose a valid time.');
  const [h, m] = time.split(':').map(Number);
  return h * 60 + m;
}
export const displayTime = (minute: number | null) =>
  minute === null ? 'When idle' : [Math.floor(minute / 60), minute % 60].map((n) => String(n).padStart(2, '0')).join(':');
export const gb = (n: number | null) => (n === null ? 'Unavailable' : (n / 1073741824).toFixed(1) + ' GiB');

export const shortGb = (n: number | null) => {
  if (n === null) return '—';
  const v = n / 1073741824;
  return (v >= 100 ? Math.round(v) : v.toFixed(1)) + ' GiB';
};

export const clampPct = (n: number) => Math.max(0, Math.min(100, Math.round(n)));

export const memoryPct = (m: Snapshot['metrics']) => (m.total > 0 ? clampPct((m.used / m.total) * 100) : 0);

export const diskUsedPct = (m: Snapshot['metrics']) =>
  m.disk && m.free !== null ? clampPct(((m.disk - m.free) / m.disk) * 100) : null;

export const meterTone = (pct: number | null): 'ok' | 'mid' | 'high' =>
  pct !== null && pct >= 90 ? 'high' : pct !== null && pct >= 75 ? 'mid' : 'ok';

export function inspectIssue(err: string | undefined): { short: string; detail: string } {
  if (!err) return { short: 'Update check unavailable', detail: 'Could not check versions on this machine.' };
  if (/not found|unknown method|unimplemented|unsupported/i.test(err)) {
    return {
      short: 'Older engine',
      detail: 'This machine is running an older Lumen engine that does not report remote updates yet.',
    };
  }
  return { short: 'Update check unavailable', detail: err };
}

export function updatePhaseLabel(u: UpdateState): string {
  if (u.error) return u.error;
  if (!u.setUp) return 'Updates unavailable';
  if (u.restartAsked) return 'Restart requested';
  switch (u.phase) {
    case 'idle':
      return u.offer ? `Build ${u.offer.build} available` : 'Up to date';
    case 'checking':
      return 'Checking…';
    case 'downloading':
      return 'Downloading';
    case 'installing':
      return 'Installing';
    default:
      return u.phase;
  }
}

/** An enqueue acknowledgement is not evidence that the remote process has restarted. */
export function updateReceipt(u: UpdateState, message: string) {
  const request = /^Requested lumen (?:Build )?(\d+)$/i.exec(message.trim());
  if (u.error || u.wentBack) return {state:'failed', text:u.error || ('Rolled back from ' + u.wentBack?.from + ' to ' + u.wentBack?.to)};
  if (request && u.build < Number(request[1])) return {state:'waiting', text:'Waiting for Build ' + request[1] + ' to start'};
  if (message && !request) return {state:'other', text:message};
  if (request || u.changed?.build === u.build) return {state:'confirmed', text:'Running Build ' + u.build};
  return null;
}
