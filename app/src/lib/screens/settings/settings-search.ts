import type { App } from '../../state/app.svelte';
import { FIND, WS } from '../../words-settings';
import { findSettings, matchesTerms, termsOf, type FindEntry, type Hit } from './settings-find';

export const nameOf = (s: string) => WS.tabs[s] ?? s;

/** Both hosts search the same controls, plus live agents and projects. */
export function settingsHits(app: App, q: string, sections: readonly string[], limit = 6) {
  const terms = termsOf(q);
  if (!terms.length) return null;
  const rowsOf = (s: string): FindEntry[] => {
    const rows = (FIND[s] ?? []).filter(([label]) => {
      switch (label) {
        case 'Computers': return !app.guest && app.has('machine-inspect');
        case 'Device testing': return !app.guest && app.has('device-lab');
        case 'Paired phones': return !app.client && app.has('machine-inspect');
        case 'Your phones and computers': return !app.client && !app.has('machine-inspect');
        case 'Pair a device': return !app.client;
        case 'Invite guest': return !app.client && !!app.set;
        case 'Guests': return !app.client && !!app.set?.guests.length;
        case WS.thisPhone: return !!app.client;
        case 'Configured MCP servers': return app.has('mcp-servers');
        case 'Dictionary': return app.has('dictionary');
        case 'Utility model': return app.has('utility-models') && !app.guest && app.agents.some(a => a.installed && !a.problem && !a.checking);
        case 'Name new threads': return app.has('thread-names');
        case 'Mark done when a pull request merges': return app.has('archive') && app.has('pull-requests');
        case 'Mark inactive threads done':
        case 'Archive done threads': return app.has('archive');
        case 'Project memory': return false; // replaced by the project picker below
        case 'GitHub for agents': return app.has('github');
        default: return true;
      }
    });
    if (s === 'agents') for (const a of app.agents) rows.push([a.name, 'agent']);
    if (s === 'projects') for (const p of app.projects) rows.push([p.name, `project ${p.path}`]);
    return rows;
  };
  const hits = findSettings(q, sections, rowsOf, nameOf, s => WS.lines[s] ?? '', limit) ?? [];
  if (!sections.includes('projects') || !app.has('memory')) return hits;

  // A memory query doubles as the project picker. Keep the project ID, never infer it from a name.
  const memory = FIND.projects.find(([label]) => label === 'Project memory');
  if (!memory) return hits;
  if (!terms.some(t => t.length >= 2 && termsOf(memory[1]).some(word => word.startsWith(t)))) return hits;
  const projects: Hit[] = [];
  for (const p of app.projects) {
    const machine = app.machine(p.machineId);
    if (!machine?.online || p.moved) continue;
    if (matchesTerms(terms, `projects ${memory.join(' ')} ${p.name} ${p.path} ${machine.name}`)) {
      projects.push({ section: 'projects', label: p.name, place: `${memory[0]} · ${machine.name}`, memoryId: p.id });
    }
  }
  return projects.concat(hits);
}
