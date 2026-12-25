// Lumen's tools and her own MCP servers (docs/TOOLS.md): the runtime checks of their methods, events and objects. Not
// in the first script: the MockEngine does not check these methods' params, and the engine does; they load with the
// tests that merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import { arr, bool, id, int, lit, num, obj, opt, str, type Check } from './schema';

export const McpValue = obj({ key: str, value: opt(str), secret: opt(bool), set: opt(bool) });
const transport = lit('stdio', 'http');
export const McpServer = obj({
  gateway: opt(bool), exceptions: opt(arr(id)),
  id,
  name: str,
  on: bool,
  projects: opt(arr(id)),
  transport,
  command: opt(str),
  args: opt(arr(str)),
  url: opt(str),
  env: opt(arr(McpValue)),
  headers: opt(arr(McpValue)),
  createdAt: num,
});
const McpServerPut = obj({
  gateway: opt(bool),
  id: opt(id),
  name: str,
  on: opt(bool),
  projects: opt(arr(id)),
  transport,
  command: opt(str),
  args: opt(arr(str)),
  url: opt(str),
  env: opt(arr(McpValue)),
  headers: opt(arr(McpValue)),
});
const McpIcon = obj({ light: opt(str), dark: opt(str) });
const McpServerIcons = obj({ server: str, icon: opt(McpIcon), tools: opt(arr(obj({ tool: str, icon: McpIcon }))) });
// Round 23 settings (polish 17, feature `mcp-state`): whether each of her servers started when the engine last asked it.
const McpServerState = obj({ server: id, started: bool, tools: opt(int), why: opt(lit('sign-in', 'no-start', 'timeout', 'no-answer')), detail: opt(str), at: num });
const PreviewAnswer = obj({ askId: id, url: opt(str), title: opt(str), console: opt(arr(str)), png: opt(str), cannot: opt(str) });
const empty = obj({});

export const TOOLS_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'preview.answer': { params: PreviewAnswer, reply: empty },
  'mcp.revoke': { params: obj({ id }), reply: empty },
  'mcp.attach': { params: obj({ id, threadId: id, attached: bool }), reply: empty },
  'mcp.discover': { params: obj({ skill: opt(id) }), reply: obj({
    skills: arr(obj({ id, name: str, description: str, source: str, path: str })),
    candidates: arr(obj({ source: str, server: McpServerPut, omitted: bool })), body: opt(str),
  }) },
  'mcp.apps': { params: obj({ threadId: id, id: opt(id), tool: opt(str), arguments: opt(str) }), reply: obj({
    cards: arr(obj({ id, entryId: id, server: str, tool: str })), html: opt(str), input: opt(str), result: opt(str),
  }) },
  'mcp.list': { params: empty, reply: obj({ servers: arr(McpServer), keystore: bool, icons: opt(arr(McpServerIcons)), states: opt(arr(McpServerState)) }) },
  'mcp.put': { params: McpServerPut, reply: obj({ server: McpServer }) },
  'mcp.remove': { params: obj({ id }), reply: empty },
  'mcp.check': { params: obj({ id }), reply: empty },
};
export const TOOLS_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = {
  'preview.ask': obj({ threadId: id, askId: id, what: lit('console', 'screenshot', 'look') }),
  mcp: obj({ servers: arr(McpServer), icons: opt(arr(McpServerIcons)), states: opt(arr(McpServerState)) }),
};
export const TOOLS_OBJECTS = { McpServer, McpValue } as const;

// Compile-time: each check describes its hand-written type.
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
type Of<C> = C extends { __t?: [infer X] } ? X : never;
const sameShapes: { server: Same<Of<typeof McpServer>, P.McpServer>; value: Same<Of<typeof McpValue>, P.McpValue> } = {
  server: true,
  value: true,
};
void sameShapes;
