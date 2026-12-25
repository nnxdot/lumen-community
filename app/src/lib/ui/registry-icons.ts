// Only public registry IDs can resolve. Never send a custom command, label or instance to the CDN.
const base = 'https://cdn.agentclientprotocol.com/registry/v1/latest/';
const aliases = new Map([['qwen','qwen-code'], ['copilot','github-copilot-cli'], ['vibe','mistral-vibe']]);
const cache = new Map<string, Promise<string | null>>();
let index: Promise<Set<string>> | undefined;

export function registryIds(json: unknown) {
  const agents = (json as { agents?: unknown })?.agents;
  const ids = new Set<string>();
  if (Array.isArray(agents)) for (const a of agents) {
    if (typeof a?.id === 'string' && /^[a-z0-9-]{1,64}$/.test(a.id) && a.icon === base + a.id + '.svg') ids.add(a.id);
  }
  return ids;
}
async function read(name: string, limit: number) {
  const controller = new AbortController();
  const timeout = setTimeout(() => controller.abort(), 5000);
  try {
    const res = await fetch(base + name, {credentials:'omit', referrerPolicy:'no-referrer', redirect:'error', signal:controller.signal});
    if (!res.ok || !res.body) throw Error('No registry response');
    const reader = res.body.getReader();
    const bytes = new Uint8Array(limit);
    let n = 0;
    while (true) {
      const {value, done} = await reader.read();
      if (done) return bytes.slice(0,n);
      if (n + value.length > limit) throw Error('Registry response too large');
      bytes.set(value,n);
      n += value.length;
    }
  } finally {clearTimeout(timeout);controller.abort();}
}

export async function registryIcon(agent: string) {
  const raw = agent.split('~')[0].slice(4).toLowerCase();
  if (!agent.startsWith('acp:') || !/^[a-z0-9-]{1,64}$/.test(raw)) return null;
  const id = aliases.get(raw) ?? raw;
  try {
    index ??= read('registry.json', 1048576).then(data => registryIds(JSON.parse(new TextDecoder().decode(data))))
      .catch(() => {index=undefined;return new Set<string>();});
    if (!(await index).has(id)) return null;
    if (!cache.has(id)) cache.set(id, read(id + '.svg',131072).then(async bytes => {
      // Always use the image decoder, never inject registry markup into the document.
      const url = URL.createObjectURL(new Blob([bytes], {type:'image/svg+xml'}));
      const img = new Image();
      img.src = url;
      try {await img.decode();return url;} catch {URL.revokeObjectURL(url);return null;}
    }).catch(() => {cache.delete(id);return null;}));
    return await cache.get(id) ?? null;
  } catch {return null;}
}
