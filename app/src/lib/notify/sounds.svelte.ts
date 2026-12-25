import type { App } from '../state/app.svelte';
import type { AlertSettings, ThreadShell } from '../protocol/types';
import { inQuietHours, readSounds, transition, type Cue, type SoundPrefs } from './sound-kit';

const key = 'lumen.deskSounds.v1';
function read() {
  try { return readSounds(localStorage.getItem(key)); } catch { return readSounds(null); }
}
export const sounds = $state({ prefs: readSounds(null) });
let alerts: AlertSettings | undefined;
let ready = false;
let context: AudioContext | undefined;
let gain: GainNode | undefined;
let source: AudioBufferSourceNode | undefined;
const buffers = new Map<Cue, AudioBuffer>();
const last = new Map<Cue, number>();
let generation = 0;

function stop() {
  generation++;
  source?.stop();
  source = undefined;
}

function releaseAudio() {
  stop();
  void context?.close().catch(() => {});
  context = undefined;
  gain = undefined;
  last.clear();
  buffers.clear();
}

function apply(prefs: SoundPrefs) {
  sounds.prefs = prefs;
  if (gain) gain.gain.value = prefs.volume / 100;
  if (!prefs.enabled) releaseAudio();
  else if (!prefs.volume) stop();
}
export function configureSounds(changes: Partial<SoundPrefs>) {
  apply({ ...sounds.prefs, ...changes });
  try { localStorage.setItem(key, JSON.stringify(sounds.prefs)); } catch { /* This window only. */ }
  if (changes.enabled) unlock();
}

function unlock() {
  if (!sounds.prefs.enabled || typeof AudioContext === 'undefined') return;
  try {
    if (!context) {
      context = new AudioContext();
      gain = context.createGain();
      gain.gain.value = sounds.prefs.volume / 100;
      gain.connect(context.destination);
    }
    if (context.state === 'suspended') void context.resume().catch(() => {});
  } catch { /* Audio is optional on restricted webviews. */ }
}

function allowed(id: Cue) {
  const p = sounds.prefs;
  return p.enabled && p.volume > 0 && !p.muted.includes(id) && ready &&
    !document.hidden && document.hasFocus() && !inQuietHours(alerts, new Date());
}

async function play(id: Cue, preview: boolean) {
  const serial = ++generation;
  try {
    const ac = context;
    if (!ac || !gain) return false;
    let buffer = buffers.get(id);
    if (!buffer) {
      const { clips } = await import('./audio/kit');
      const bytes = atob(clips[id].split(',')[1]);
      buffer = await ac.decodeAudioData(Uint8Array.from(bytes, c => c.charCodeAt(0)).buffer);
      if (context !== ac) return false;
      buffers.set(id, buffer);
    }
    // Don't queue an unsolicited sound to play after a later user gesture.
    if (serial !== generation || (!preview && !allowed(id))) return true;
    if (ac.state !== 'running') return false;
    source?.stop();
    const node = ac.createBufferSource();
    node.buffer = buffer;
    node.connect(gain);
    node.onended = () => { if (source === node) source = undefined; };
    node.start();
    source = node;
    return true;
  } catch { return false; }
}

export function previewSound(id: Cue) {
  unlock();
  return play(id, true);
}

export function cue(id: Cue) {
  if (!allowed(id)) return;
  const now = performance.now();
  // Coalesce bursts, especially groups of helpers finishing at once.
  if (now - (last.get(id) ?? -Infinity) < (id === 'helper' ? 1500 : 350)) return;
  last.set(id, now);
  void play(id, false);
}

export function soundForChange(before: ThreadShell | undefined, next: ThreadShell) {
  if (!sounds.prefs.enabled) return;
  const id = transition(before, next, Date.now());
  const kind = next.attention.kind;
  if (alerts && (kind === 'request' || kind === 'question' || kind === 'failure' || kind === 'review') && !alerts.kinds[kind]) return;
  if (id) cue(id);
}

export function installSounds(app: App) {
  apply(read());
  const sync = (e: StorageEvent) => { if (e.key === key || e.key === null) apply(read()); };
  window.addEventListener('storage', sync);
  const off = $effect.root(() => {
    const enabled = $derived(sounds.prefs.enabled);
    $effect(() => {
      if (!enabled) return;
      window.addEventListener('pointerdown', unlock, true);
      window.addEventListener('pointerup', unlock, true);
      window.addEventListener('keydown', unlock, true);
      window.addEventListener('blur', stop);
      return () => {
        window.removeEventListener('pointerdown', unlock, true);
        window.removeEventListener('pointerup', unlock, true);
        window.removeEventListener('keydown', unlock, true);
        window.removeEventListener('blur', stop);
      };
    });
    $effect(() => {
      if (!enabled || app.status !== 'open' || !app.info) return;
      if (!app.has('alerts')) {
        ready = true;
        return () => { ready = false; };
      }
      // Remain silent until the current engine's Pause and Quiet hours are known.
      let stale = false;
      const unlisten = app.engine.listen(f => {
        if (f.event !== 'alerts') return;
        stale = true;
        alerts = f.data.settings;
        ready = true;
        if (inQuietHours(alerts, new Date())) stop();
      });
      void app.engine.call('alerts.get', {}).then(r => {
        if (!stale) { alerts = r.settings; ready = true; }
      }).catch(() => {});
      return () => { stale = true; unlisten(); ready = false; alerts = undefined; };
    });
  });
  return () => {
    off();
    window.removeEventListener('storage', sync);
    releaseAudio();
  };
}
