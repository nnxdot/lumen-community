// An opaque frame may request one visible, reviewable call. The host supplies the card, server and conversation.
export type Call = { id: string | number; tool: string; args: string };
export const validId = (id: unknown): id is Call['id'] =>
  (typeof id === 'string' && id.length <= 128) || (typeof id === 'number' && Number.isSafeInteger(id));

export function readCall(message: unknown): Call | null {
  const m = message as { jsonrpc?: unknown; id?: unknown; method?: unknown; params?: { name?: unknown; arguments?: unknown } } | null;
  if (m?.jsonrpc !== '2.0' || !validId(m.id) || m.method !== 'tools/call') return null;
  const tool = m.params?.name;
  if (typeof tool !== 'string' || !/^[a-zA-Z0-9_.-]{1,128}$/.test(tool)) return null;
  const args = m.params?.arguments ?? {};
  if (typeof args !== 'object' || Array.isArray(args)) return null;
  try {
    const raw = JSON.stringify(args);
    if (raw.length > 32768 || !raw.startsWith('{')) return null;
    return { id: m.id, tool, args: raw };
  } catch { return null; }
}

export function context(dark: boolean, mobile = false, variables: Record<string, string> = {}) {
  return { theme: dark ? 'dark' : 'light', displayMode: 'inline', availableDisplayModes: ['inline'], platform: mobile ? 'mobile' : 'desktop', styles: { variables } };
}

export function handshake(dark: boolean, mobile = false, variables: Record<string, string> = {}) {
  return {
    protocolVersion: '2026-01-26',
    hostInfo: { name: 'Lumen Next', version: '41' },
    hostCapabilities: { serverTools: {} },
    hostContext: context(dark, mobile, variables),
  };
}
