import test from 'node:test';
import assert from 'node:assert/strict';
import { readVisual, chartFile } from '../src/lib/markdown/visual.ts';
import { importCodePalette } from '../src/lib/theme/vscode.ts';

test('chart links accept a project path, reject traversal, URLs and absolute paths', () => {
  for (const path of ['../private', '/absolute.txt', 'a/../b', 'c:\\file', 'https://invalid', 'a\u0000b', '.', '//share', 'file:example']) {
    assert.equal(chartFile(path), undefined);
  }
  const points = readVisual(JSON.stringify({ type: 'line', data: [
    { label: 'one', value: 1, file: 'source/my file.ts', threadId: 't-123' },
    { label: 'two', value: 2, file: '//server', threadId: 'https://example.org' },
  ] }))?.points;
  assert.equal(points?.[0].file, 'source/my file.ts');
  assert.equal(points?.[0].threadId, 't-123');
  assert.equal(points?.[1].threadId, undefined);
  assert.equal(points?.[1].file, undefined);
});

test('VS Code colours accept comments, escaped text, token scopes and trailing commas', () => {
  const p = importCodePalette(String.raw`{
    "name": "Sea \"Blue\" //,}", // label
    "colors": { "editor.background":"#012345", "terminal.ansiBrightBlue":"#00f", },
    /* token */ "tokenColors":[{"scope":["keyword.control.ts","entity.name.function"],"settings":{"foreground":"#abcdef"}}],
    "semanticTokenColors":{"type":"#fff"},
  }`, 'theme.jsonc');
  assert.equal(p.name, 'Sea "Blue" //,}');
  assert.equal(p.editor.kw, '#abcdef');
  assert.equal(p.editor.call, '#abcdef');
  assert.equal(p.editor.type, '#fff');
  assert.equal(p.terminal.background, '#012345');
  assert.equal(p.terminal.brightBlue, '#00f');
});

test('theme import refuses external includes and CSS expressions as colour sources', () => {
  assert.throws(() => importCodePalette('{"include":"some/file"}', 'x'));
  assert.throws(() => importCodePalette('{"colors":{"editor.background":"url(x)"}}', 'x'));
});
