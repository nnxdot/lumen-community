import type { Row } from './rows';

// Partition the full Needs you list before paging. Preserve the board's urgency
// order within each section, including the order of equally ranked alerts.
export function attention(needs: Row[]) {
  const blockers: Row[] = [], requests: Row[] = [], ready: Row[] = [];
  for (const row of needs) {
    if (row.kind === 'ready') ready.push(row);
    else if (row.pr?.checks === 'failing' || row.pr?.review === 'changes'
      || row.alert?.kind === 'secret' || row.alert?.level === 'critical' || row.alert?.level === 'high') blockers.push(row);
    else requests.push(row);
  }
  return [
    { title: 'Blockers', icon: 'circle-alert', rows: blockers },
    { title: 'Requests', icon: 'inbox', rows: requests },
    { title: 'Ready to review', icon: 'git-pull-request', rows: ready },
  ].filter(group => group.rows.length);
}

export function attentionPage(groups: ReturnType<typeof attention>, offset: number, size: number) {
  let start = 0;
  return groups.flatMap(group => {
    const rows = group.rows.slice(Math.max(0, offset - start), Math.max(0, offset + size - start));
    start += group.rows.length;
    return rows.length ? [{ ...group, rows, total: group.rows.length }] : [];
  });
}
