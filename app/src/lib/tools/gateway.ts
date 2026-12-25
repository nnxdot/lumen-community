import type { McpServer, ThreadShell, InstalledSkill, McpCandidate } from '../protocol/types';

export function attachment(s: McpServer, thread: Pick<ThreadShell, 'id' | 'projectId'>) {
  const scope = !s.projects?.length || (!!thread.projectId && s.projects.includes(thread.projectId));
  const reason = !s.on ? 'Server off' : !scope ? 'Outside this project' : '';
  return { reason, attached: !reason && !!s.gateway === !!s.exceptions?.includes(thread.id) };
}

export function matches(query: string, ...fields: string[]) {
  const haystack = fields.join(' ').toLowerCase();
  return query.toLowerCase().trim().split(/\s+/).every(q => haystack.includes(q));
}

/** Copies are common across plugin caches. Keep every path selectable. */
export function skillGroups(skills: InstalledSkill[], query: string) {
  const groups = new Map<string, InstalledSkill[]>();
  for (const skill of skills) {
    if (!matches(query, skill.name, skill.description, skill.source, skill.path)) continue;
    const key = JSON.stringify([skill.source, skill.name]);
    const group = groups.get(key);
    if (group) group.push(skill);
    else groups.set(key, [skill]);
  }
  return [...groups.values()];
}

// Only collapse identical imports. Distinct commands or environments need independent review.
export function imports(candidates: McpCandidate[]) {
  const unique = new Map<string, McpCandidate>();
  for (const item of candidates) unique.set(JSON.stringify(item), item);
  return [...unique.values()];
}
