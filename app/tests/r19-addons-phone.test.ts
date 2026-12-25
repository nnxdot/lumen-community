// Round 19 (lane addons-phone): add-ons on a phone and a Fold: which parts are offered, the share sheet's prompt, the
// stand-in frame, and guards that the Android pieces stay as built. The safety lines are named for ADDONS.md §1.
import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import { fill, offered, onHere, shareParts, sharedText, SHARE_MOST } from '../src/lib/addons-phone/parts';
import { FRAME_CSP, FRAME_SANDBOX } from '../src/lib/addons/screens/frame-doc';
import { phoneScene } from '../src/lib/engine/mock/addons-scenes';
import type { AddonInfo } from '../src/lib/addons-phone/types';

// Joined at merge: lane phone's stand-in data is now the one mock's `phone` scene.
const DEMO_LIST: AddonInfo[] = phoneScene().map((x) => x.info);
const read = (p: string) => fs.readFileSync(new URL(p, import.meta.url), 'utf8');
const ids = (o: { addon: AddonInfo; part: { id: string } }[]) => o.map((x) => `${x.addon.id}/${x.part.id}`);

describe('which add-on parts a phone and a Fold offer', () => {
  it('a part names its devices; absent is all', () => {
    expect(onHere({ kind: 'pane', id: 'a', active: true }, 'phone')).toBe(true);
    expect(onHere({ kind: 'pane', id: 'a', active: true, on: ['computer'] }, 'fold')).toBe(false);
    expect(onHere({ kind: 'pane', id: 'a', active: true, on: ['all'] }, 'fold')).toBe(true);
  });

  it('share parts: phone and Fold only, active, on add-ons enabled here', () => {
    expect(ids(shareParts(DEMO_LIST, 'phone', { guest: false }))).toEqual(['today/clip', 'deploy/bug']);
    expect(ids(shareParts(DEMO_LIST, 'fold', { guest: false }))).toEqual(['today/clip']);
    expect(shareParts(DEMO_LIST, 'computer', { guest: false })).toEqual([]);
  });

  it('an add-on turned off for this device by id offers nothing', () => {
    const one = { ...DEMO_LIST[0], devices: { 'dev-1': { name: 'A phone', on: false } } };
    expect(offered([one], 'pane', 'phone', { guest: false, deviceId: 'dev-1' })).toEqual([]);
    expect(offered([one], 'pane', 'phone', { guest: false, deviceId: 'dev-2' })).toHaveLength(1);
  });

  it('safety_6_guest_sees_no_addon: a guest device is offered no pane and no share part', () => {
    for (const k of ['pane', 'share', 'card', 'command']) expect(offered(DEMO_LIST, k, 'phone', { guest: true })).toEqual([]);
    expect(shareParts(DEMO_LIST, 'phone', { guest: true })).toEqual([]);
  });

  it('safety_7_imported_screens_only: an imported add-on’s inactive parts never show', () => {
    const shared = DEMO_LIST.filter((a) => a.origin === 'imported');
    expect(offered(shared, 'notify-action', 'phone', { guest: false })).toEqual([]);
    expect(offered(shared, 'share', 'phone', { guest: false })).toEqual([]);
  });
});

describe('the share sheet', () => {
  it('fills a prompt in one pass: words in what was shared are never fields', () => {
    expect(fill('Sum up:\n\n{{shared}} ({{date}})', { shared: 'see {{date}} and {{shared}}', date: '2 December 2026' })).toBe(
      'Sum up:\n\nsee {{date}} and {{shared}} (2 December 2026)',
    );
    expect(fill('{{thread.title}} in {{project.name}} {{other}}', { shared: '', date: '', threadTitle: 'T', projectName: 'P' })).toBe('T in P {{other}}');
  });

  it('puts a subject above the text, once, and cuts it', () => {
    expect(sharedText('https://x.dev/a', 'A page')).toBe('A page\nhttps://x.dev/a');
    expect(sharedText('A page: https://x.dev/a', 'A page')).toBe('A page: https://x.dev/a');
    expect(sharedText('', 'Only a subject')).toBe('Only a subject');
    expect(sharedText('x'.repeat(SHARE_MOST + 5), '').length).toBe(SHARE_MOST);
  });

  it('safety_4_share_never_sends: a share only fills a message box', () => {
    const src = read('../src/lib/addons-phone/share.svelte.ts') + read('../src/lib/addons-phone/ShareSheet.svelte');
    for (const never of ['threadSend', 'thread.send', 'create(', 'pendingAnswer', 'pending.answer', 'engine.call']) expect(src).not.toContain(never);
    expect(src).toContain('handoff.draft');
  });
});

describe('the pane page’s frame (joined at merge: lane screens’ AddonFrame)', () => {
  it('safety_1_no_same_origin: the page draws screens’ frame, sandboxed allow-scripts only, under the contract’s CSP', () => {
    expect(read('../src/lib/addons-phone/AddonPage.svelte')).toContain('<AddonFrame');
    expect(FRAME_SANDBOX).toBe('allow-scripts');
    const f = read('../src/lib/addons/screens/AddonFrame.svelte');
    expect(f).not.toMatch(/allow-same-origin["'`\s]/);
    expect(f).toContain('sandbox={FRAME_SANDBOX}');
    expect(FRAME_CSP).toBe("default-src 'none'; script-src blob: 'unsafe-inline'; style-src blob: 'unsafe-inline'; img-src blob: data:; font-src blob: data:");
  });

  it('safety_2_no_network: the phone’s page loads no frame or script of its own', () => {
    const d = read('../src/lib/addons-phone/AddonPage.svelte');
    expect(d).not.toMatch(/<iframe|fetch\(|XMLHttpRequest|WebSocket/);
  });
});

describe('the Android pieces stay as built', () => {
  const man = read('../src-tauri/gen/android/app/src/main/AndroidManifest.xml');
  const kt = read('../src-tauri/gen/android/app/src/main/java/fyi/nnx/lumen/next/PushNotices.kt');
  const act = read('../src-tauri/gen/android/app/src/main/java/fyi/nnx/lumen/next/MainActivity.kt');
  it('the main activity accepts text, images and PDFs for review', () => {
    expect(man.match(/android\.intent\.action\.SEND"/g)).toHaveLength(1);
    expect(man).toContain('android:label="@string/share_target"');
    expect(man).toContain('android:mimeType="text/plain"');
    expect(read('../src-tauri/gen/android/app/src/main/res/values/addons.xml')).toContain('>Lumen<');
    expect(man).toContain('android.intent.action.SEND_MULTIPLE');
    expect(man).toContain('android:mimeType="image/*"');
    expect(man).toContain('android:mimeType="application/pdf"');
    expect(act).toMatch(/nativeShared\(text, subject,\s*token\)/);
  });
  it('an add-on key asks to unlock, carries its own target, and add-ons have a channel of their own', () => {
    expect(kt).toContain('.setAuthenticationRequired(true)');
    expect(kt).toContain('k.text("asked").ifEmpty { s.text("asked") }');
    expect(kt).toContain('s.text("channelId").ifEmpty { CHANNEL_ID }');
  });
});
