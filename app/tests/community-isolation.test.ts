import { readFileSync } from 'node:fs';
import { expect, it } from 'vitest';

const read = (path: string) => readFileSync(path, 'utf8');
const native = (path: string) => read('src-tauri/' + path);
const id = 'fyi.nnx.lumen.community';

it('keeps Community identities and Android shortcut targets distinct', () => {
  for (const name of ['tauri.conf.json', 'tauri.ios.conf.json']) {
    expect(JSON.parse(native(name)).identifier).toBe(id);
  }
  expect(native('gen/android/app/build.gradle.kts')).toContain('applicationId = "' + id + '"');
  expect(native('gen/apple/project.yml')).toContain('PRODUCT_BUNDLE_IDENTIFIER: ' + id);
  const xml = native('gen/android/app/src/main/res/xml/shortcuts.xml');
  const targets = [...xml.matchAll(/android:targetPackage="([^"]+)"/g)].map(m => m[1]);
  expect(new Set(targets)).toEqual(new Set([id]));
});

it('registers Community pairing separately', () => {
  const manifest = native('gen/android/app/src/main/AndroidManifest.xml');
  expect(manifest).toContain('android:scheme="lumen-community"');
  expect(manifest).not.toMatch(/android:scheme="lumen(-next)?"|lumen\.nnx\.fyi/);
  for (const path of ['Info.plist', 'gen/apple/lumen-next_iOS/Info.plist']) {
    expect(native(path)).toContain('<string>lumen-community</string>');
    expect(native(path)).not.toMatch(/<string>lumen(-next)?<\/string>/);
  }
});

it('isolates data and service overrides from the official app', () => {
  for (const [code, setting] of [
    [read('../crates/lumen-proto/src/lib.rs'), 'HOME'],
    [native('src/bridge.rs'), 'ENGINE'],
    [read('../crates/lumen-relay-link/src/account/mod.rs'), 'ACCOUNT_SERVICE'],
    [read('../crates/lumen-update/src/lib.rs'), 'UPDATE_URL'],
    [native('src/analytics.rs'), 'ANALYTICS_URL'],
    [native('src/live.rs'), 'BETA_FEEDBACK_URL'],
  ]) {
    expect(code).toContain('"LUMEN_COMMUNITY_' + setting + '"');
    expect(code).not.toContain('"LUMEN_NEXT_' + setting + '"');
    expect(code).not.toContain('"LUMEN_' + setting + '"');
  }
});
