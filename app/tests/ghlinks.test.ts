// Round 16, lane ghlinks: what a GitHub link names (every form Lumen opens itself, and the pages it leaves to the
// browser), the short forms drawn as links in text (and never in code, in a link's own words or inside a path or an
// address), where a link opens, and the MockEngine's gh methods for any repository by its name, each reply passing the
// protocol's strict checks.
import { beforeEach, describe, expect, it } from 'vitest';
import { ghSplit, readGh, ghLabel } from '../src/lib/screens/git/gh-ref';
import { inline, parseWhole, type Inline } from '../src/lib/markdown/parse';
import { MockEngine } from '../src/lib/engine/mock/MockEngine';
import { world } from '../src/lib/engine/mock/sets';
import { check } from '../src/lib/protocol/schema';
import { GITHUB_METHODS } from '../src/lib/protocol/schema-github';
import type { Method } from '../src/lib/protocol/types';
import { EngineError } from '../src/lib/protocol/types';

const G = 'https://github.com';

describe('A GitHub link read', () => {
  it('reads every page Lumen opens itself', () => {
    expect(readGh(`${G}/facebook/react/issues/1`)).toMatchObject({ repo: 'facebook/react', k: 'issue', n: 1 });
    expect(readGh(`${G}/facebook/react/issues/1#issuecomment-123`)).toMatchObject({ k: 'issue', n: 1 });
    expect(readGh(`${G}/microsoft/vscode/pull/12`)).toMatchObject({ repo: 'microsoft/vscode', k: 'pr', n: 12 });
    expect(readGh(`${G}/a/b/pull/12/files`)).toMatchObject({ k: 'pr', n: 12, tab: 'files' });
    expect(readGh(`${G}/a/b/pull/12/changes`)).toMatchObject({ k: 'pr', tab: 'files' });
    expect(readGh(`${G}/a/b/pull/12/commits`)).toMatchObject({ k: 'pr', tab: 'commits' });
    expect(readGh(`${G}/a/b/pull/12/commits/abcdef1`)).toMatchObject({ k: 'pr', tab: 'commits' });
    expect(readGh(`${G}/a/b/pull/12/checks`)).toMatchObject({ k: 'pr', tab: 'checks' });
    expect(readGh(`${G}/a/b/pull/12#discussion_r99`)).toMatchObject({ k: 'pr', n: 12 });
    expect(readGh(`${G}/a/b/pull/12?w=1`)).toMatchObject({ k: 'pr', n: 12 });
    expect(readGh(`${G}/a/b/commit/ABCDEF1234567`)).toMatchObject({ k: 'commit', sha: 'abcdef1234567' });
    expect(readGh(`${G}/a/b/tree/main`)).toMatchObject({ k: 'tree', ref: 'main' });
    expect(readGh(`${G}/a/b/tree/main/src/lib`)).toMatchObject({ k: 'tree', ref: 'main', path: 'src/lib' });
    expect(readGh(`${G}/a/b/blob/main/src/a%20b.ts#L10-L20`)).toMatchObject({ k: 'blob', ref: 'main', path: 'src/a b.ts' });
    expect(readGh(`${G}/vercel/next.js`)).toMatchObject({ repo: 'vercel/next.js', k: 'repo' });
    expect(readGh(`${G}/a/b/`)).toMatchObject({ repo: 'a/b', k: 'repo' });
    expect(readGh(`${G}/a/b.git`)).toMatchObject({ repo: 'a/b', k: 'repo' });
    expect(readGh('https://www.github.com/a/b/issues/3')).toMatchObject({ repo: 'a/b', n: 3 });
    expect(readGh('http://github.com/a/b/issues/3')).toMatchObject({ n: 3 });
    expect(readGh(`${G}/a/.github`)).toMatchObject({ repo: 'a/.github' });
  });
  it('leaves every other page to the browser', () => {
    for (const href of [
      `${G}`,
      `${G}/`,
      `${G}/facebook`,
      `${G}/a/b/actions`,
      `${G}/a/b/releases/tag/v1`,
      `${G}/a/b/issues`,
      `${G}/a/b/pulls`,
      `${G}/a/b/wiki/Home`,
      `${G}/a/b/issues/0`,
      `${G}/a/b/issues/abc`,
      `${G}/a/b/commit/xyz1234`,
      `${G}/a/b/commit/abc12`,
      `${G}/settings/applications`,
      `${G}/login/device`,
      `${G}/orgs/a/people`,
      `${G}/marketplace/actions`,
      `${G}/-a/b`,
      `${G}/a-/b`,
      `${G}/a/..`,
      'https://github.com.evil.example/a/b/issues/1',
      'https://evil.example/github.com/a/b/issues/1',
      'https://github.com@evil.example/a/b/issues/1',
      'https://gist.github.com/a/123',
      'https://api.github.com/repos/a/b',
      'ftp://github.com/a/b',
    ])
      expect(readGh(href), href).toBeNull();
  });
  it('names what it opens', () => {
    expect(ghLabel(readGh(`${G}/facebook/react/issues/1`)!)).toBe('facebook/react #1');
    expect(ghLabel(readGh(`${G}/a/b/commit/abcdef1234`)!)).toBe('a/b @abcdef1');
    expect(ghLabel(readGh(`${G}/a/b/blob/main/README.md`)!)).toBe('a/b · README.md');
    expect(ghLabel(readGh(`${G}/a/b`)!)).toBe('a/b');
  });
});

describe('Short forms in text', () => {
  const links = (v: string) => ghSplit(v).filter((x) => x.t !== 'text');
  it('owner/repo#123, owner/repo@sha and #123', () => {
    expect(links('see facebook/react#1 and microsoft/vscode#1.')).toEqual([
      { t: 'link', href: `${G}/facebook/react/issues/1`, v: 'facebook/react#1' },
      { t: 'link', href: `${G}/microsoft/vscode/issues/1`, v: 'microsoft/vscode#1' },
    ]);
    expect(links('fixed in vercel/next.js@a1b2c3d4e5')).toEqual([{ t: 'link', href: `${G}/vercel/next.js/commit/a1b2c3d4e5`, v: 'vercel/next.js@a1b2c3d4e5' }]);
    expect(links('closes #12, see (#3)')).toEqual([
      { t: 'num', n: 12, v: '#12' },
      { t: 'num', n: 3, v: '#3' },
    ]);
    expect(links('#7 at the start')).toEqual([{ t: 'num', n: 7, v: '#7' }]);
  });
  it('keeps the words around them whole', () => {
    expect(ghSplit('a facebook/react#1 b').map((x) => x.v).join('')).toBe('a facebook/react#1 b');
    expect(ghSplit('no forms here')).toEqual([{ t: 'text', v: 'no forms here' }]);
  });
  it('never inside a word, a path, an address, an entity or a colour', () => {
    for (const v of ['issue#12', 'C#1', 'a/b/c#1', 'path/to/x#1', '&#123;', 'x.y/z#1', 'git@github.com:a/b', 'a/b#1x', 'a/b#1-2', '#0', '#012', 'me@abc1234', 'a/b@xyz1234', 'a/b@abc12', 'https://x.example/a/b#1', '~a/b#1', 'orgs/x#1', 'settings/x#1', 'a/b.git#1'])
      expect(links(v), v).toEqual([]);
  });
  it('drawn as links by the reply reader, never in code or a link’s own words', () => {
    const kinds = (xs: Inline[]): string[] => xs.flatMap((x) => (x.t === 'link' ? [`link:${x.href || '#' + x.num}`] : 'c' in x ? kinds(x.c) : [x.t]));
    expect(kinds(inline('see facebook/react#1'))).toEqual(['text', `link:${G}/facebook/react/issues/1`]);
    expect(kinds(inline('**a/b#2** and *#3*'))).toEqual([`link:${G}/a/b/issues/2`, 'text', 'link:#3']);
    expect(kinds(inline('`a/b#2` and `#3`'))).toEqual(['code', 'text', 'code']);
    expect(kinds(inline('[a/b#2](https://example.com)'))).toEqual(['link:https://example.com']);
    expect(kinds(inline('<https://github.com/a/b/issues/2>'))).toEqual([`link:${G}/a/b/issues/2`]);
    const fenced = parseWhole('```\nfacebook/react#1 and #2\n```');
    expect(fenced[0].t).toBe('code');
    const quoted = parseWhole('> a/b#5');
    expect(quoted[0].t === 'quote' && kinds(quoted[0].c)).toEqual([`link:${G}/a/b/issues/5`]);
  });
});

// The MockEngine, as the app's pages call it for any repository (round 16): every reply passes the strict checks.
describe('Any repository in the MockEngine', () => {
  let e: MockEngine;
  // eslint-disable-next-line @typescript-eslint/no-explicit-any
  const call = async (m: Method, p: any): Promise<any> => {
    const spec = GITHUB_METHODS[m]!;
    expect(check(spec.params, p, true), `${m} params`).toEqual([]);
    const r = await e.call(m, p as never);
    expect(check(spec.reply, r, true), `${m} reply`).toEqual([]);
    return r;
  };
  beforeEach(async () => {
    e = new MockEngine(world('demo'), { still: true, speed: 0 });
    await e.hello({ token: 't', client: { name: 'test', version: '0' } });
    await e.sync();
  });
  it('reads an issue, a pull request and the page of any repository by its name', async () => {
    const at = { repo: 'facebook/react' };
    expect((await call('gh.issue', { ...at, number: 1 })).issue).toMatchObject({ repo: 'facebook/react', number: 1 });
    expect((await call('gh.pr', { ...at, number: 2 })).pr).toMatchObject({ repo: 'facebook/react', number: 2 });
    // A pull request's number read as an issue comes back with the pull request's address.
    expect((await call('gh.issue', { ...at, number: 2 })).issue.url).toBe(`${G}/facebook/react/pull/2`);
    expect((await call('gh.repo', at)).repo).toMatchObject({ repo: 'facebook/react' });
    await call('gh.issueComment', { ...at, number: 1, body: 'Thanks' });
    expect((await call('gh.issue', { ...at, number: 1 })).issue.events.at(-1)).toMatchObject({ body: 'Thanks' });
  });
  it('says what it cannot read, in gh’s words', async () => {
    await expect(e.call('gh.issue', { repo: 'acme/private-thing', number: 1 } as never)).rejects.toMatchObject({ code: 'conflict' });
    await expect(e.call('gh.issue', { repo: 'a/b/c', number: 1 } as never)).rejects.toBeInstanceOf(EngineError);
    await e.call('gh.signOut' as Method, {} as never);
    await expect(e.call('gh.issue', { repo: 'facebook/react', number: 1 } as never)).rejects.toMatchObject({ code: 'unavailable', message: 'gh is not signed in' });
  });
});
