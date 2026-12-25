import { invoke, Channel } from '@tauri-apps/api/core';
import { DecodeQueue, Phrases, resampler } from './phrases';
import type { Ears, Hearing } from './speech';

export type Model = 'tiny' | 'base' | 'small';
export type Item = { id: Model; bytes: number; installed: boolean; present: boolean };
export type Action = 'install' | 'import' | 'verify' | 'delete';

export function localAvailable() {
  return '__TAURI_INTERNALS__' in window && !!navigator.mediaDevices?.getUserMedia && !!window.AudioContext &&
    !['standin', 'none', 'download'].includes(new URLSearchParams(location.search).get('speech') ?? '');
}

export function models() {
  return invoke<Item[]>('dictation_models');
}

export function manage(id: Model, action: Action, tick: (n: number) => void) {
  const progress = new Channel<number>();
  progress.onmessage = tick;
  return invoke<void>('dictation_manage', { id, action, progress });
}

export function localListen(model: Model, ears: Ears, lang: string, modelError?: () => void): Hearing {
  let closed = false;
  let stopping = false;
  let context: AudioContext | undefined;
  let stream: MediaStream | undefined;
  let node: ScriptProcessorNode | undefined;
  const language = lang.split(/[-_]/)[0].toLowerCase();
  const queue = new DecodeQueue(
    async (pcm, preview) => {
      try {
        return await invoke<string>('dictation_decode', pcm, { headers: { 'x-model': model, 'x-language': language, 'x-preview': preview ? '1' : '0' } });
      } catch (e) {
        if (!closed && (e === 'integrity' || e === 'load' || e === 'memory' || e === 'storage')) modelError?.();
        throw e;
      }
    },
    (text, clip) => {
      const words = clip.paragraph && text ? '\n\n' + text : text;
      if (clip.final) ears.final(words);
      else ears.part(words);
    },
    (failed) => finish(failed ? 'failed' : undefined),
  );
  const phrases = new Phrases((clip) => queue.add(clip), () => ears.activity?.(), 'LumenSpeech' in window);
  function release() {
    if (node) {
      node.onaudioprocess = null;
      node.disconnect();
    }
    stream?.getTracks().forEach((t) => {
      t.onended = null;
      t.stop();
    });
    if (context) void context.close().catch(() => {});
    context = undefined;
    stream = undefined;
    node = undefined;
    window.removeEventListener('pagehide', lost);
    document.removeEventListener('visibilitychange', visibility);
  }
  function finish(why?: Parameters<Ears['end']>[0]) {
    if (closed) return;
    closed = true;
    queue.cancel();
    release();
    ears.end(why);
  }
  function lost() { finish('no-mic'); }
  function visibility() { if (document.hidden) finish('failed'); }

  async function capture() {
    try {
      if (document.hidden) throw new Error();
      window.addEventListener('pagehide', lost);
      document.addEventListener('visibilitychange', visibility);
      const source = await navigator.mediaDevices.getUserMedia({ audio: { channelCount: 1, echoCancellation: true, noiseSuppression: true }, video: false });
      if (closed || stopping) return source.getTracks().forEach((t) => t.stop());
      stream = source;
      const mic = source.getAudioTracks()[0];
      if (!mic || mic.readyState !== 'live') return lost();
      mic.onended = lost;
      try {
        context = new AudioContext({ sampleRate: 16000 });
      } catch {
        context = new AudioContext();
      }
      const mono = resampler(context.sampleRate);
      // ScriptProcessor works on embedded WebViews without loading worklet
      // code from a blob or relaxing Lumen's content security policy.
      node = context.createScriptProcessor(1024, 1, 1);
      node.onaudioprocess = (event) => {
        if (!closed && !stopping) {
          const level = phrases.push(mono(event.inputBuffer.getChannelData(0)));
          ears.level?.(level);
          if (phrases.idle) ears.idle?.();
        }
      };
      context.createMediaStreamSource(source).connect(node);
      node.connect(context.destination); // output stays silent
      const audio = context;
      const timer = setTimeout(() => { if (audio.state !== 'running' && !stopping) finish('failed'); }, 5000);
      try {
        await audio.resume();
      } finally {
        clearTimeout(timer);
      }
    } catch (e) {
      if (closed || stopping) return;
      const name = (e as Error)?.name;
      finish(name === 'NotAllowedError' || name === 'SecurityError' ? 'denied' : name === 'NotFoundError' || name === 'NotReadableError' ? 'no-mic' : 'failed');
    }
  }
  queueMicrotask(() => { if (!closed) void capture(); });
  return {
    stop() {
      if (closed || stopping) return;
      stopping = true;
      release();
      phrases.flush();
      queue.stop();
    },
    cancel: () => finish(),
  };
}
