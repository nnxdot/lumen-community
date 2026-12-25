// Round 16 (lane android): the phone's crash notes reach Settings → Health and Copy details for a report.
import { afterEach, describe, expect, it } from 'vitest';
import fs from 'node:fs';
import { asRecord, crashLines, parseNotes, phoneCrashes, clearPhoneCrashes } from '../src/lib/phone/crash-note';

const g = globalThis as { LumenAndroid?: unknown };
afterEach(() => {
  delete g.LumenAndroid;
});

describe('the phone crash note', () => {
  it('keeps only the fields of a record, each of its kind', () => {
    expect(asRecord({ id: 'android-native-1', at: 5, words: 'The app stopped in native code (SIGABRT)', place: 'libc.so!abort', version: '0.1.0 (1000)', extra: 'x' })).toEqual({
      id: 'android-native-1',
      at: 5,
      words: 'The app stopped in native code (SIGABRT)',
      place: 'libc.so!abort',
      version: '0.1.0 (1000)',
    });
    expect(asRecord({ id: 1, at: 5, words: 'w' })).toBeNull();
    expect(asRecord('nope')).toBeNull();
    expect(parseNotes('not json')).toEqual([]);
    expect(parseNotes('{"a":1}')).toEqual([]);
  });

  it('reads nothing off Android, and the notes through LumenAndroid on it', () => {
    expect(phoneCrashes()).toEqual([]);
    let cleared = false;
    g.LumenAndroid = {
      crashNotes: () => JSON.stringify([{ id: 'android-renderer-1', at: Date.UTC(2026, 11, 1, 20, 31), words: "The page's renderer crashed", version: '0.1.0 (1000)' }]),
      clearCrashNotes: () => (cleared = true),
    };
    const got = phoneCrashes();
    expect(got).toHaveLength(1);
    expect(crashLines(got)).toEqual(["Last crashes on this phone: 2026-12-01 20:31 UTC, The page's renderer crashed, 0.1.0 (1000)"]);
    clearPhoneCrashes();
    expect(cleared).toBe(true);
  });

  it('a bridge that throws reads as no notes', () => {
    g.LumenAndroid = {
      crashNotes: () => {
        throw new Error('gone');
      },
    };
    expect(phoneCrashes()).toEqual([]);
    expect(crashLines()).toEqual([]);
  });
});

// The Android fixes live in Kotlin and in the shell's Rust, which these tests can't run; they were seen working on the
// emulator (docs/reports/R16-ANDROID.md). This keeps each one from being dropped by a later change.
describe('the Android crash fixes stay in place', () => {
  const read = (p: string) => fs.readFileSync(new URL(`../src-tauri/${p}`, import.meta.url), 'utf8');
  const kt = 'gen/android/app/src/main/java/fyi/nnx/lumen/next/';
  it('Back at the first screen puts the app behind instead of closing it', () => {
    const activity = read(`${kt}MainActivity.kt`);
    expect(activity).toContain("window.__lumenBack()");
    expect(activity).toContain('result == "true"');
    expect(activity).toMatch(/!webView\.canGoBack\(\)\) \{[\s\S]{0,800}moveTaskToBack\(true\)/);
  });
  it('a dead renderer is answered, so it does not take the app with it', () => {
    // Set for every cargo run (an Android build runs cargo twice), so wry's generated client always has it.
    const cfg = fs.readFileSync(new URL('../../.cargo/config.toml', import.meta.url), 'utf8');
    expect(cfg).toMatch(/\[env\]\s*WRY_RUSTWEBVIEWCLIENT_CLASS_EXTENSION = '''\s*override fun onRenderProcessGone\(view: WebView, detail: RenderProcessGoneDetail\): Boolean \{\s*return MainActivity\.rendererGone\(view, detail\)/);
    expect(read(`${kt}MainActivity.kt`)).toMatch(/fun rendererGone\(view: WebView, detail: android\.webkit\.RenderProcessGoneDetail\?\): Boolean/);
  });
  it('a closed activity ends the process at once on Android, without exit()', () => {
    expect(read('src/lib.rs')).toMatch(/RunEvent::Exit => \{[\s\S]{0,1600}#\[cfg\(target_os = "android"\)\][\s\S]{0,200}_exit\(0\)/);
  });
  it('Stay connected answers every start with its notice', () => {
    const stay = read(`${kt}Stay.kt`);
    expect(stay).toMatch(/onStartCommand[\s\S]{0,200}foreground\(\)/);
    expect(stay).toContain('if (!StayService.running) try { ContextCompat.startForegroundService(app, service) }');
  });
  it("Tauri builds only once Android's main thread was free, so its start-up question can't time out", () => {
    expect(read('src/lib.rs')).toMatch(/#\[cfg\(target_os = "android"\)\]\s*\{[\s\S]{0,200}main_idle::wait\([\s\S]{0,400}let builder = tauri::Builder::default\(\);/);
    expect(read(`${kt}MainActivity.kt`)).toContain('addIdleHandler { nativeMainIdle(); false }');
  });
  it('every way into the app installs the crash note first', () => {
    for (const f of ['MainActivity.kt', 'Stay.kt', 'PushNotices.kt']) expect(read(`${kt}${f}`)).toContain('CrashNote.install(');
  });
});
