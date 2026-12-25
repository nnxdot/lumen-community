import { expect, it } from 'vitest';
import { attention, attentionPage } from '../src/lib/screens/review/attention';
import { lists } from '../src/lib/screens/review/rows';
import type { BoardPr, ReviewBoard } from '../src/lib/protocol/types-review';

const repo = 'owner/example';
function pr(number: number, changes: Partial<BoardPr>): BoardPr {
  return {
    number, repo, why: 'asked', state: 'open', author: 'sam', head: 'branch', base: 'main',
    title: String(number), url: '', at: number, checks: 'passing', review: 'required',
    add: 1, del: 0, comments: 0, ...changes,
  };
}
const board: ReviewBoard = {
  at: 1, repos: [{ repo, health: 'passing' }], issues: [],
  prs: [pr(1, {}), pr(2, { why: 'mine', review: 'changes' }), pr(3, { checks: 'failing' }),
    pr(4, { why: 'other' }), pr(5, { repo: 'elsewhere/other' })],
  alerts: [{ repo, number: 6, kind: 'secret', title: 'Token', at: 1, url: '', level: 'none' }],
};

it('groups blockers before requests, retaining only scoped actionable items', () => {
  const view = lists(board, [{ id: 't', agentId: 'a', title: 'Ready', at: 2, project: 'Example' }],
    repo, () => undefined, id => id, () => repo);
  const groups = attention(view.needs);
  expect(groups.map(g => g.rows.map(r => r.title))).toEqual([['Token', '3', '2'], ['1'], ['Ready']]);
  expect(groups[0].rows[1].status).toContain('Checks failing');
  expect(view.quiet.map(r => r.number)).toEqual([4]);
  expect(view.prs.map(r => r.number)).toEqual([3, 1, 2, 4]);
  const middle = attentionPage(groups, 2, 2);
  expect(middle.map(g => [g.total, g.rows[0].number])).toEqual([[3, 2], [1, 1]]);
  const pages = [0, 2, 4].flatMap(offset => attentionPage(groups, offset, 2)).flatMap(g => g.rows);
  expect(pages).toEqual(groups.flatMap(g => g.rows));
  expect(attentionPage(groups, 5, 2)).toEqual([]);
});
