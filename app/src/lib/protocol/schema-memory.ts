// A project's memory (docs/MEMORY.md): the runtime checks of its replies, its event and its objects. Not in the first
// script: the MockEngine does not check these methods' params, and the engine does; they load with the tests that
// merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { arr, bool, id, int, lit, num, obj, opt, str, type Check } from './schema';

/** An offer under a reply. schema.ts's AgentEntry leaves out its `offers`: a test checks them with this. */
export const MemoryOffer = obj({ id, text: str, state: lit('offered', 'saved', 'dismissed'), noteId: opt(id) });
export const MemoryNote = obj({
  id,
  text: str,
  on: bool,
  by: lit('person', 'agent'),
  agentId: opt(str),
  threadId: opt(id),
  at: num,
  changedAt: opt(num),
});
export const ProjectMemory = obj({
  projectId: id,
  on: bool,
  notes: arr(MemoryNote),
  given: obj({ notes: int, bytes: int, left: int }),
  files: arr(str),
  origin: opt(str),
});
const memory = obj({ memory: ProjectMemory });
const empty = obj({});

/** The memory methods' params and replies. */
export const MEMORY_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'memory.get': { params: obj({ projectId: id }), reply: memory },
  'memory.set': { params: obj({ projectId: id, on: bool }), reply: memory },
  'memory.put': { params: obj({ projectId: id, id: opt(id), text: opt(str), on: opt(bool), threadId: opt(id) }), reply: obj({ note: MemoryNote }) },
  'memory.remove': { params: obj({ projectId: id, id }), reply: empty },
  'memory.order': { params: obj({ projectId: id, ids: arr(id) }), reply: empty },
  'memory.offer': { params: obj({ threadId: id, entryId: id, offerId: id, save: bool, text: opt(str) }), reply: obj({ note: opt(MemoryNote) }) },
};

const given = obj({ notes: int, bytes: int, left: int });
export const MemoryChange = obj({ projectId: id, on: bool, given, count: int, note: opt(MemoryNote), gone: opt(id), order: opt(arr(id)) });
export const MEMORY_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = { memory: MemoryChange };
export const MEMORY_OBJECTS = { MemoryNote, ProjectMemory, MemoryOffer } as const;

// Compile-time: each check describes its hand-written type.
type Of<C> = C extends { __t?: [infer X] } ? X : never;
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
const sameShapes: { note: Same<Of<typeof MemoryNote>, P.MemoryNote>; memory: Same<Of<typeof ProjectMemory>, P.ProjectMemory>; offer: Same<Of<typeof MemoryOffer>, P.MemoryOffer>; change: Same<Of<typeof MemoryChange>, P.MemoryChange> } = {
  change: true,
  note: true,
  memory: true,
  offer: true,
};
void sameShapes;
