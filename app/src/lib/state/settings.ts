// What Settings does (docs/SETTINGS.md): changes the engine's settings, adds and removes ACP agents, reads what the
// engine is, and words the details for a report. Loaded with Settings, never in the first page.
import type { App } from './app.svelte';
import type * as P from '../protocol/types';
import { EngineError } from '../protocol/types';
import { WS } from '../words-settings';
import { WAB } from '../words-about';

/** The app's own version, as it says in hello. */
export const APP_VERSION = '0.1.0';

export type EngineAbout = P.Reply<'settings.get'>;

export async function readSettings(app: App): Promise<EngineAbout | null> {
  try {
    const r = await app.engine.call('settings.get', {});
    app.settings = r.settings;
    return r;
  } catch {
    return null;
  }
}

/** One change; the reply is taken at once (the settings event follows and says the same). */
export async function setSettings(app: App, p: P.SettingsSetParams, said?: string) {
  try {
    const r = await app.engine.call('settings.set', p);
    app.settings = r.settings;
    if (said) app.say(said);
    return true;
  } catch (e) {
    app.fail(e);
    return false;
  }
}

/** Splits arguments as typed: by spaces, keeping what is inside straight quotes together. */
export function splitArgs(text: string): string[] {
  const out: string[] = [];
  const re = /"([^"]*)"|'([^']*)'|(\S+)/g;
  for (const m of text.matchAll(re)) out.push(m[1] ?? m[2] ?? m[3] ?? '');
  return out;
}

/** An ACP agent's id from its name: letters and digits, the rest a dash. */
export function acpId(name: string, taken: string[]): string {
  const base = (name.normalize('NFKD').replace(/[^A-Za-z0-9]+/g, '-').replace(/^-+|-+$/g, '').toLowerCase() || 'agent').slice(0, 32);
  let id = base;
  for (let n = 2; taken.includes(id); n++) id = `${base}-${n}`;
  return id;
}

export async function acpPut(app: App, p: P.Params<'acp.put'>, machineId?: string) {
  try {
    // R22: on another computer of the set by its machine id (SET.md, "One door").
    const r = await app.engine.call('acp.put', (machineId ? { ...p, machineId } : p) as P.Params<'acp.put'>);
    app.say(WS.acpAdded(r.agent.name));
    return true;
  } catch (e) {
    if (e instanceof EngineError && e.code === 'conflict') app.warn(WS.acpBusy(p.name ?? p.id));
    else app.fail(e);
    return false;
  }
}

export async function acpRemove(app: App, id: string, name: string, machineId?: string) {
  try {
    await app.engine.call('acp.remove', (machineId ? { id, machineId } : { id }) as P.Params<'acp.remove'>);
    app.say(WS.acpRemoved(name));
    return true;
  } catch (e) {
    if (e instanceof EngineError && e.code === 'conflict') app.warn(WS.acpBusy(name));
    else app.fail(e);
    return false;
  }
}

/** The details for a report: versions, the system, the agents and the engine's parts. No path, no name of a
 *  project, thread or computer, no token. */
export function details(app: App, about: EngineAbout | null, phone?: { os: string; version: string | null } | null): string {
  const a = about?.about;
  const agents = app.agents.map((x) => `${x.name} ${!x.installed ? 'not found' : [x.version, x.problem].filter(Boolean).join(', ') || 'found'}`);
  const size = typeof window !== 'undefined' ? `${window.innerWidth} by ${window.innerHeight}` : '';
  const engine = a ? `Engine ${a.version}, protocol ${a.protocol}, ${WS.osName(a.os)} ${a.arch}` : `Engine ${app.info?.version ?? 'unknown'}, protocol ${app.info?.protocol ?? 'unknown'}`;
  // Round 15 (lane about): a phone's details say which part is the phone and which the computer it steers, each
  // labelled; a computer's are as they were.
  const head = app.client
    ? [`${WAB.phoneDetails}: Lumen Next ${APP_VERSION}${phone ? `, ${WAB.systemLine(WS.osName(phone.os), phone.version)}` : ''}, ${app.layout} layout, ${size}`, `${WAB.computerDetails}: ${engine}`]
    : [`Lumen Next ${APP_VERSION}, ${app.layout} layout, a computer, ${size}`, engine];
  const lines = [
    ...head,
    `Engine parts: ${(app.info?.features ?? []).join(', ') || 'none'}`,
    `Agents: ${agents.join('; ') || 'none'}`,
    `Projects: ${app.projects.length}, threads: ${app.all.length}`,
    `Agent: ${typeof navigator !== 'undefined' ? navigator.userAgent : ''}`,
  ];
  return lines.join('\n') + '\n';
}
