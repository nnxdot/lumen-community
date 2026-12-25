import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { handle } from '../src/lib/engine/mock/tools';
import { agentsFor } from '../src/lib/tools/servers.svelte';
import type { Agent, McpServer } from '../src/lib/protocol/types';
import { attachment, matches } from '../src/lib/tools/gateway';
import { readCall, handshake } from '../src/lib/tools/app-rpc';
import { findSettings } from '../src/lib/screens/settings/settings-find';
import { FIND, WS } from '../src/lib/words-settings';
import { settingsGroups } from '../src/lib/screens/settings/settings-groups';

describe('Skills & MCP', () => {
  it('shows Prism once for attached servers with stored credentials', () => {
    const prism = { id: 'harness', name: 'Prism', installed: true } as Agent;
    const server = { headers: [{ key: 'Authorization', secret: true, set: true }] } as McpServer;
    expect(agentsFor(server, [prism, prism])).toEqual([prism]);
    expect(agentsFor(server, [{ ...prism, installed: false }])).toEqual([]);
  });
  it('gates the shared settings tab without losing Tools on older engines', () => {
    for (const desktop of [true, false]) {
      const tabs = (feature: string) => settingsGroups(f => f === feature, desktop).flatMap(g => g.panes);
      expect(tabs('mcp-gateway')).toContain('skills');
      expect(tabs('mcp-servers')).toContain('tools');
      expect(tabs('mcp-servers')).not.toContain('skills');
    }
    const hits = (panes: string[]) => findSettings('mcp', panes, key => FIND[key] ?? [], key => WS.tabs[key], key => WS.lines[key]);
    expect(hits(['tools', 'skills'])?.map(h => h.section)).not.toContain('tools');
    expect(hits(['tools'])?.[0].section).toBe('tools');
    expect(matches('claude  review', 'Review changes', 'Claude Code')).toBe(true);
    expect(matches('claude  review', 'Review', 'Codex')).toBe(false);
  });
  it('keeps gateway access opt-in and native access opt-out across edits, with project checks and revocation', async () => {
    const shell = { id: 'one', projectId: 'p' };
    const w = { threads: [{ shell }, { shell: { id: 'two', projectId: 'q' } }], mcp: [] as McpServer[], mcpSecrets: new Map() };
    const mock = { w, emit() {}, now: () => 1 } as never;
    await handle(mock, 'mcp.put', { name: 'demo', transport: 'http', gateway: true, projects: ['p'], url: 'https://example.invalid', headers: [{ key: 'Authorization', value: 'secret-demo', secret: true }] });
    const server = () => w.mcp[0];
    const id = server().id;
    expect(JSON.stringify(server())).not.toContain('secret-demo');
    expect(attachment(server(), shell).attached).toBe(false);
    await expect(handle(mock, 'mcp.attach', { id, threadId: 'two', attached: true })).rejects.toThrow();
    await handle(mock, 'mcp.attach', { id, threadId: 'one', attached: true });
    expect(attachment(server(), shell).attached).toBe(true);
    expect(attachment(server(), { ...shell, projectId: 'q' }).attached).toBe(false);
    await handle(mock, 'mcp.revoke', { id });
    expect(server().exceptions).toEqual([]);
    expect(w.mcpSecrets.size).toBe(0);
    expect(attachment(server(), shell).attached).toBe(false);
    expect(server().gateway).toBe(true);
    await handle(mock, 'mcp.put', { ...server(), gateway: false, on: true });
    expect(attachment(server(), shell).attached).toBe(true);
    await handle(mock, 'mcp.attach', { id, threadId: 'one', attached: false });
    expect(attachment(server(), shell).attached).toBe(false);
  });
});

describe('MCP App host', () => {
  const call = { jsonrpc: '2.0', id: 0, method: 'tools/call', params: { name: 'read', arguments: { key: 'demo' }, threadId: 'wrong', server: 'wrong' } };
  it('passes only the tool and its reviewed argument snapshot', () => {
    expect(readCall(call)).toEqual({ id: 0, tool: 'read', args: '{"key":"demo"}' });
    expect(handshake(true).hostCapabilities).toEqual({ serverTools: {} });
    for (const method of ['ui/open-link', 'resources/read', 'thread.send', 'ui/message']) expect(readCall({ ...call, method })).toBeNull();
    for (const args of [[], true, 'x', { data: 'x'.repeat(32769) }, { data: 2n }]) expect(readCall({ ...call, params: { name: 'a', arguments: args } })).toBeNull();
    for (const name of ['../hello', 'a b', 'a\n', '', 123]) expect(readCall({ ...call, params: { name } })).toBeNull();
  });
  it('uses the isolated shell frame and checks the opaque sender before handling requests', () => {
    const source = readFileSync('src/lib/tools/McpApp.svelte', 'utf8');
    expect(source).toContain('sandbox="allow-scripts"');
    expect(source).toContain('e.source !== frame.contentWindow');
    expect(source).toContain("e.origin !== 'null'");
    expect(source).not.toContain('srcdoc=');
    expect(readFileSync('src/lib/markdown/card-csp.txt', 'utf8')).toContain("connect-src 'none'");
  });
});

it('opens the demo app, reviews one call and makes a revoked card unusable', async () => {
  const w = { threads: [{ shell: { id: 't', access: 'auto' }, entries: [{ type: 'agent', id: 'reply' }] }], mcp: [] as McpServer[] };
  const m = { w, emit() {}, now: () => 1 } as never;
  const { candidates } = await handle(m, 'mcp.discover', {}) as import('../src/lib/protocol/types').McpDiscovery;
  expect(candidates[0].server.on).toBe(false);
  await handle(m, 'mcp.put', { ...candidates[0].server, on: true });
  const id = w.mcp[0].id;
  const apps = async (params = {}) => await handle(m, 'mcp.apps', { threadId: 't', ...params }) as import('../src/lib/protocol/types').McpAppsReply;
  expect((await apps()).cards).toEqual([]);
  await handle(m, 'mcp.attach', { id, threadId: 't', attached: true });
  const [card] = (await apps()).cards;
  expect(card.entryId).toBe('reply');
  const opened = await apps({ id: card.id });
  expect(opened.html).toContain('ui/initialize');
  const call = readCall({ jsonrpc: '2.0', method: 'tools/call', id: 2, params: { name: 'refresh', arguments: {} } })!;
  const action = { id: card.id, tool: call.tool, arguments: call.args };
  await expect(apps({ ...action, threadId: 'another' })).rejects.toThrow();
  await expect(apps({ ...action, tool: 'delete' })).rejects.toThrow();
  expect((await apps(action)).result).toContain('refreshed');
  await handle(m, 'mcp.revoke', { id });
  await expect(apps(action)).rejects.toThrow();
});
