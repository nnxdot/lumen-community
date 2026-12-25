// Every file in Next/fixtures/protocol, read into the protocol's runtime checks. Strict: a field the types lack,
// or one they need and the file lacks, fails. Files in tolerant/ must pass the lenient check a client uses and
// must not break the app's state.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { EVENTS as EVENTS0, Frames, METHODS as METHODS0, OBJECTS as OBJECTS0, check, type Check } from '../src/lib/protocol/schema';
import { MEMORY_EVENTS, MEMORY_METHODS, MEMORY_OBJECTS, MemoryOffer } from '../src/lib/protocol/schema-memory';
import { PUSH_EVENTS, PUSH_METHODS, PUSH_OBJECTS } from '../src/lib/protocol/schema-push';
import { NOTICE_METHODS } from '../src/lib/protocol/schema-notice';
import { ACCOUNT_EVENTS, ACCOUNT_METHODS, ACCOUNT_OBJECTS } from '../src/lib/protocol/schema-account';
import { PREVIEW_EVENTS, PREVIEW_METHODS, PREVIEW_OBJECTS } from '../src/lib/protocol/schema-preview';
import { GITHUB_EVENTS, GITHUB_METHODS, GITHUB_OBJECTS } from '../src/lib/protocol/schema-github';
import { BOTS_EVENTS, BOTS_METHODS, BOTS_OBJECTS } from '../src/lib/protocol/schema-bots';
import { SET_EVENTS, SET_METHODS, SET_OBJECTS } from '../src/lib/protocol/schema-set';
import { UPDATE_EVENTS, UPDATE_METHODS, UPDATE_OBJECTS } from '../src/lib/protocol/schema-updates';
import { SCHEDULE_EVENTS, SCHEDULE_METHODS, SCHEDULE_OBJECTS } from '../src/lib/protocol/schema-schedules';
import { REPLY_METHODS } from '../src/lib/protocol/schema-reply';
import { FILES_METHODS } from '../src/lib/protocol/schema-files';
import { SETUP_EVENTS, SETUP_METHODS, SETUP_OBJECTS } from '../src/lib/protocol/schema-setup';
import { TOOLS_EVENTS, TOOLS_METHODS, TOOLS_OBJECTS } from '../src/lib/protocol/schema-tools';
import { SPEND_EVENTS, SPEND_METHODS, SPEND_OBJECTS } from '../src/lib/protocol/schema-spend';
import { REVIEW_BOARD_EVENTS, REVIEW_BOARD_METHODS, REVIEW_BOARD_OBJECTS } from '../src/lib/protocol/schema-review';
import { HEALTH_EVENTS, HEALTH_METHODS, HEALTH_OBJECTS } from '../src/lib/protocol/schema-health';
import { CHANNELS_EVENTS, CHANNELS_METHODS, CHANNELS_OBJECTS } from '../src/lib/protocol/schema-channels';
import { PROJECTS_EVENTS, PROJECTS_METHODS, PROJECTS_OBJECTS } from '../src/lib/protocol/schema-projects';
import { CLOUD_EVENTS, CLOUD_METHODS } from '../src/lib/protocol/schema-cloud';
import { SIDE_EVENTS, SIDE_METHODS } from '../src/lib/protocol/schema-side';
import { INSTANCES_METHODS, INSTANCES_OBJECTS } from '../src/lib/protocol/schema-instances';
import { IMPORT_EVENTS, IMPORT_METHODS, IMPORT_OBJECTS } from '../src/lib/protocol/schema-import';
import { THEME_EVENTS, THEME_METHODS, THEME_OBJECTS } from '../src/lib/protocol/schema-themes';
import { ADDON_EVENTS, ADDON_METHODS, ADDON_OBJECTS } from '../src/lib/protocol/schema-addons';
import { PET_EVENTS, PET_METHODS } from '../src/lib/protocol/schema-pets';
import { PROJECT_MOVE_METHODS } from '../src/lib/protocol/schema-project-move';
import { COMPUTER_EVENTS, COMPUTER_METHODS, COMPUTER_OBJECTS } from '../src/lib/protocol/schema-computer';
import type { Method } from '../src/lib/protocol/types';

// fileURLToPath, not the URL's pathname: on Windows that is `/B:/…`, which names no folder.
// LUMEN_FIXTURES: another copy to read, such as the fixtures as committed before a lane added its own.
const DIR = process.env.LUMEN_FIXTURES || path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../fixtures/protocol');
const files = fs.existsSync(DIR) ? fs.readdirSync(DIR).filter((f: string) => f.endsWith('.json')) : [];
const tolerant = fs.existsSync(path.join(DIR, 'tolerant')) ? fs.readdirSync(path.join(DIR, 'tolerant')).filter((f: string) => f.endsWith('.json')) : [];
const read = (f: string) => JSON.parse(fs.readFileSync(path.join(DIR, f), 'utf8'));
const pascal = (s: string) => s.replace(/(^|-)([a-z])/g, (_, __, c: string) => c.toUpperCase());
// The memory's shapes are kept out of the first script (schema-memory.ts): merged here, so every fixture is checked in full.
const METHODS = { ...METHODS0, ...MEMORY_METHODS, ...PUSH_METHODS, ...ACCOUNT_METHODS, ...PREVIEW_METHODS, ...BOTS_METHODS, ...SET_METHODS, ...UPDATE_METHODS, ...SCHEDULE_METHODS, ...REPLY_METHODS, ...FILES_METHODS, ...SETUP_METHODS, ...TOOLS_METHODS, ...SPEND_METHODS, ...GITHUB_METHODS, ...NOTICE_METHODS, ...HEALTH_METHODS, ...CHANNELS_METHODS, ...PROJECTS_METHODS, ...CLOUD_METHODS, ...SIDE_METHODS, ...INSTANCES_METHODS, ...IMPORT_METHODS, ...THEME_METHODS, ...ADDON_METHODS, ...PET_METHODS, ...PROJECT_MOVE_METHODS, ...COMPUTER_METHODS, ...REVIEW_BOARD_METHODS } as typeof METHODS0;
const EVENTS = { ...EVENTS0, ...MEMORY_EVENTS, ...PUSH_EVENTS, ...ACCOUNT_EVENTS, ...PREVIEW_EVENTS, ...BOTS_EVENTS, ...SET_EVENTS, ...UPDATE_EVENTS, ...SCHEDULE_EVENTS, ...SETUP_EVENTS, ...TOOLS_EVENTS, ...SPEND_EVENTS, ...GITHUB_EVENTS, ...HEALTH_EVENTS, ...CHANNELS_EVENTS, ...PROJECTS_EVENTS, ...CLOUD_EVENTS, ...SIDE_EVENTS, ...IMPORT_EVENTS, ...THEME_EVENTS, ...ADDON_EVENTS, ...PET_EVENTS, ...COMPUTER_EVENTS, ...REVIEW_BOARD_EVENTS } as typeof EVENTS0;
const OBJECTS = { ...OBJECTS0, ...MEMORY_OBJECTS, ...PUSH_OBJECTS, ...ACCOUNT_OBJECTS, ...PREVIEW_OBJECTS, ...BOTS_OBJECTS, ...SET_OBJECTS, ...UPDATE_OBJECTS, ...SCHEDULE_OBJECTS, ...SETUP_OBJECTS, ...TOOLS_OBJECTS, ...SPEND_OBJECTS, ...GITHUB_OBJECTS, ...HEALTH_OBJECTS, ...CHANNELS_OBJECTS, ...PROJECTS_OBJECTS, ...INSTANCES_OBJECTS, ...IMPORT_OBJECTS, ...THEME_OBJECTS, ...ADDON_OBJECTS, ...COMPUTER_OBJECTS, ...REVIEW_BOARD_OBJECTS };
const METHOD_NAMES = Object.keys(METHODS) as Method[];

/** A reply's offers (MEMORY.md) are checked on their own: schema.ts's AgentEntry leaves them out of the first script. */
function offersApart(v: unknown, strict: boolean, errors: string[], at = '$'): unknown {
  if (Array.isArray(v)) return v.map((x, i) => offersApart(x, strict, errors, `${at}[${i}]`));
  if (!v || typeof v !== 'object') return v;
  const o: Record<string, unknown> = {};
  for (const [k, x] of Object.entries(v)) {
    if (k === 'offers' && (v as { type?: string }).type === 'agent') {
      if (!Array.isArray(x)) errors.push(`${at}.offers: expected an array`);
      else x.forEach((y, i) => errors.push(...check(MemoryOffer, y, strict, `${at}.offers[${i}]`)));
    } else o[k] = offersApart(x, strict, errors, `${at}.${k}`);
  }
  return o;
}

/** Which check a file name stands for, and how to apply it. */
export function checkerFor(file: string, raw: unknown, strict: boolean): { what: string; errors: string[] } {
  const apart: string[] = [];
  const v = offersApart(raw, strict, apart);
  const r = checkerForParts(file, v, strict);
  return { what: r.what, errors: [...apart, ...r.errors] };
}
function checkerForParts(file: string, v: unknown, strict: boolean): { what: string; errors: string[] } {
  const base = file.replace(/\.json$/, '');
  if (base.startsWith('method.')) {
    const rest = base.slice('method.'.length);
    const m = METHOD_NAMES.filter((x) => rest === x || rest.startsWith(x + '.')).sort((a, b) => b.length - a.length)[0];
    if (!m) return { what: base, errors: [`no method for ${file}`] };
    const part = rest.slice(m.length + 1).split('.')[0];
    if (part !== 'params' && part !== 'reply') return { what: base, errors: [`neither params nor reply: ${file}`] };
    return { what: `${m} ${part}`, errors: check(METHODS[m][part], v, strict) };
  }
  if (base.startsWith('event.')) {
    const errors = check(Frames.event, v, false);
    const f = v as { event: string; data: unknown };
    const chk = EVENTS[f.event as keyof typeof EVENTS];
    if (!chk) return { what: `event ${f.event}`, errors: strict ? [`no event ${f.event}`] : [] };
    return { what: `event ${f.event}`, errors: [...errors, ...check(chk, f.data, strict, '$.data')] };
  }
  if (base.startsWith('frame.')) {
    const kind = base.slice('frame.'.length);
    if (kind === 'request') {
      const f = v as { method: Method; params: unknown };
      const spec = METHODS[f.method];
      return { what: 'frame request', errors: [...check(Frames.request, v, strict), ...(spec ? check(spec.params, f.params, strict, '$.params') : [`no method ${f.method}`])] };
    }
    if (kind === 'reply.ok') return { what: 'frame reply ok', errors: check(Frames.replyOk, v, strict) };
    if (kind === 'reply.err') return { what: 'frame reply err', errors: check(Frames.replyErr, v, strict) };
    return { what: base, errors: [`unknown frame ${file}`] };
  }
  if (base.startsWith('engine-file')) return { what: 'engine.json', errors: check(Frames.engineFile, v, strict) };
  const type = pascal(base.split('.')[0]) as keyof typeof OBJECTS;
  const chk = OBJECTS[type] as Check<unknown> | undefined;
  if (!chk) return { what: base, errors: [`no type ${type} for ${file}`] };
  return { what: type, errors: check(chk, v, strict) };
}

describe('protocol fixtures', () => {
  // As the Rust fixtures test does: a wrong folder (once `/B:/…` on Windows) must fail, not pass with none.
  it('finds the fixtures', () => {
    expect(files.length, `fixtures in ${DIR}`).toBeGreaterThan(90);
  });
  for (const f of files) {
    it(f, () => {
      const r = checkerFor(f, read(f), true);
      expect(r.errors, `${f} as ${r.what}`).toEqual([]);
    });
  }
  for (const f of tolerant) {
    it(`tolerant/${f} reads without failing`, () => {
      const r = checkerFor(f, read(path.join('tolerant', f)), false);
      expect(r.errors, `tolerant/${f} as ${r.what}`).toEqual([]);
    });
  }
});
