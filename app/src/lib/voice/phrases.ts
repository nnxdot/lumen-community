// Whisper takes mono audio at 16 kHz. Keep a short pre-roll so that
// opening consonants survive the energy gate. Nothing persists across hearings.
const RATE = 16_000;
const FRAME = 320;
export type Clip = { pcm: Uint8Array; final: boolean; paragraph: boolean };

// A few WebViews accept only the hardware rate. Average over each output
// interval, carrying the fractional boundary across callbacks (e.g. 44.1 kHz).
export function resampler(rate: number) {
  if (rate === RATE) return (input: Float32Array) => input;
  if (!Number.isInteger(rate) || rate < RATE || rate > 192000) throw new RangeError('sample rate');
  let phase = 0;
  let sum = 0;
  return (input: Float32Array) => {
    const result = new Float32Array(Math.floor((phase + input.length * RATE) / rate));
    let n = 0;
    for (const sample of input) {
      const take = Math.min(rate - phase, RATE);
      sum += take * sample;
      phase += take;
      if (phase === rate) {
        result[n++] = sum / rate;
        phase = RATE - take;
        sum = phase * sample;
      }
    }
    return result;
  };
}

export class Phrases {
  private samples: Int16Array;
  private used = 0;
  private quiet = 0;
  private voiced = 0;
  private preview = 0;
  private spoke = false;
  // Manual local dictation can release the microphone after a long pause.
  get idle() { return this.spoke && this.quiet >= 250; }
  private paragraph = false;
  private floor = 0.002;
  private energy = 0;
  private emit: (c: Clip) => void;
  private activity: () => void;

  constructor(emit: (c: Clip) => void, activity: () => void, mobile = false) {
    // Android converts every byte into a JSON number. Bound the temporary
    // array even on a long uninterrupted turn.
    this.samples = new Int16Array((mobile ? 6 : 16) * RATE);
    this.emit = emit;
    this.activity = activity;
  }

  push(input: Float32Array) {
    let peak = 0;
    for (const x of input) {
      this.samples[this.used++] = Math.round(Math.max(-1, Math.min(1, x)) * 32767);
      this.energy += x * x;
      if (this.used % FRAME) continue;
      const rms = Math.sqrt(this.energy / FRAME);
      peak = Math.max(peak, rms);
      this.energy = 0;
      if (rms > Math.max(0.006, this.floor * 3)) {
        if (!this.voiced) this.paragraph = this.quiet >= 100;
        this.voiced++;
        this.quiet = 0;
        if (this.voiced === 6) {
          this.spoke = true;
          this.activity();
        }
      } else {
        this.quiet++;
        this.floor = Math.min(0.012, this.floor * 0.97 + rms * 0.03);
      }
      if (this.voiced === 0 && this.used > 10 * FRAME) {
        this.samples.copyWithin(0, FRAME, this.used);
        this.used -= FRAME;
      } else if (this.used === this.samples.length || (this.voiced && this.quiet >= 32)) {
        this.flush();
      } else if (this.voiced >= 6 && this.quiet === 0 && this.used - this.preview >= FRAME * 40) {
        this.preview = this.used;
        this.clip(false);
      }
    }
    return Math.min(1, peak * 8);
  }

  private clip(final: boolean) {
    const pcm = new Uint8Array(this.samples.buffer.slice(0, this.used * 2));
    this.emit({ pcm, paragraph: this.paragraph, final });
  }

  flush() {
    if (this.voiced >= 6) this.clip(true);
    this.used = this.voiced = this.preview = this.energy = 0;
  }
}

// One decoder per hearing. Drop superseded previews on slow devices, never
// drop settled words silently. Cancelling suppresses even the in-flight reply.
export class DecodeQueue {
  private clips: Clip[] = [];
  private busy = false;
  private closed = false;
  private cancelled = false;
  private decode: (pcm: Uint8Array, preview: boolean) => Promise<string>;
  private give: (text: string, clip: Clip) => void;
  private end: (failed?: boolean) => void;

  constructor(decode: (pcm: Uint8Array, preview: boolean) => Promise<string>, give: (text: string, clip: Clip) => void, end: (failed?: boolean) => void) {
    this.decode = decode;
    this.give = give;
    this.end = end;
  }

  add(clip: Clip) {
    if (this.cancelled || this.closed) return;
    if (this.clips.at(-1)?.final === false) this.clips.pop();
    if (this.clips.length >= 4) {
      this.cancel();
      this.end(true);
      return;
    }
    this.clips.push(clip);
    void this.next();
  }

  stop() {
    this.closed = true;
    void this.next();
  }

  cancel() {
    this.cancelled = true;
    this.clips = [];
  }

  private async next() {
    if (this.cancelled || this.busy) return;
    this.busy = true;
    try {
      while (this.clips.length) {
        const clip = this.clips.shift()!;
        const text = await this.decode(clip.pcm, !clip.final);
        if (this.cancelled) return;
        // While recording, even an older partial is useful. Otherwise a decoder
        // slower than the preview interval will never show a single word.
        if (clip.final || (!this.closed && text.trim())) this.give(text, clip);
      }
      if (this.closed) this.end();
    } catch {
      if (!this.cancelled) this.end(true);
      this.cancel();
    } finally {
      this.busy = false;
    }
  }
}

export function recommend(cores: number, gb?: number, mobile = false) {
  if (mobile || cores < 6 || (gb != null && gb < 6)) return 'tiny';
  return cores >= 12 && gb != null && gb >= 8 ? 'small' : 'base';
}
