import type { App } from '../../state/app.svelte';

const prefix = 'lumen-community://prompt?d=';
export type SharedPrompt = { text: string; repo?: string; model?: string };

// Only words and optional public names travel. Never resolve an embedded thread link on
// the recipient's machine. Bound the whole URI to the shell's existing deep-link limit.
function valid(p: SharedPrompt) {
  return p && Object.keys(p).every(k => ['text', 'repo', 'model'].includes(k))
    && typeof p.text === 'string' && !!p.text.trim() && !/[\x00-\x08\x0b\x0c\x0e-\x1f\x7f\u202a-\u202e\u2066-\u2069]|lumen:thread\//i.test(p.text)
    && (p.repo === undefined || (typeof p.repo === 'string' && /^[\w-]{1,39}\/[\w.-]{1,100}$/.test(p.repo)))
    && (p.model === undefined || (typeof p.model === 'string' && /^[\w][\w./:+-]{0,127}$/.test(p.model)));
}

export function promptLink({ text, repo, model }: SharedPrompt) {
  if (typeof text !== 'string' || text.length > 2048 || !valid({ text, repo, model })) return null;
  const data = new TextEncoder().encode(JSON.stringify({ text, repo, model }));
  const link = prefix + btoa(String.fromCharCode(...data)).replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
  return link.length <= 2048 ? link : null;
}

export function readPrompt(link: string): SharedPrompt | null {
  if (link.length > 2048 || !link.startsWith(prefix)) return null;
  const data = link.slice(prefix.length);
  if (!/^[\w-]+$/.test(data)) return null;
  try {
    const bytes = Uint8Array.from(atob(data.replaceAll('-', '+').replaceAll('_', '/')), c => c.charCodeAt(0));
    const value = JSON.parse(new TextDecoder('utf8', { fatal: true }).decode(bytes));
    return valid(value) && promptLink(value) === link ? value : null;
  } catch {
    return null;
  }
}

export function openPrompt(app: App, link: string) {
  const p = readPrompt(link);
  if (!p || app.guest || app.creating) return app.warn('Could not open this prompt link.');
  // Never select another machine, add a project, or change providers from a link.
  const matches = p.repo ? app.projects.filter(x => x.repo?.toLowerCase() === p.repo!.toLowerCase() && app.machine(x.machineId)?.self) : [];
  const projectId = matches.length === 1 ? matches[0].id : undefined;
  const ready = app.agents.filter(a => a.installed && !a.problem && !a.bot);
  const agent = ready.find(a => a.id === app.settings?.defaultAgent) ?? ready[0];
  const model = agent?.models.find(m => m.id === p.model)?.id;
  if (app.phone) app.pstack = [];
  app.settingsTab = null;
  app.menu = app.sideOverlay = false;
  if (app.layout === 'computer' && (app.view === 'git' || app.nav === 'schedules' || app.nav === 'spend')) app.setNav('inbox');
  app.openNew({ text: p.text, agentId: agent?.id ?? '', projectId, model, picked: projectId ?? '', access: 'plan' });
  const missing = [!projectId && p.repo, !model && p.model].filter(Boolean);
  app.say('Shared draft · Review before sending.' + (missing.length ? ' Could not select ' + missing.join(', ') : ''));
}
