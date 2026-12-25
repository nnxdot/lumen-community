// Round 24, lane pets: the composer pet's settings and the pets she keeps.
//
// The settings (Settings → Appearance → Composer pet) are this device's own, as the accent and Motion are, kept in the
// browser's storage: which pet (None by default), whether each agent brings its own (tinted in its colour), Move, and
// the side it sits on. Move is off by itself while the system asks for reduced motion (effects.svelte.ts reads it).
//
// The pets she keeps (imported or drawn) are the engine's where it has feature `pets` (`pet.list`, `pet.save`,
// `pet.delete`, events `pet` and `pet.gone`), so every device that talks to that computer has them, as it has its
// themes. Without it they are kept in this browser only.
import type { App } from '../state/app.svelte';
import { checkPet, type PetFile, type PetKept } from './format';
import { isBuiltIn } from './sprites';

export const SIDES = ['left', 'right'] as const;
export type Side = (typeof SIDES)[number];
export interface PetPrefs {
  /** 'none', a built-in pet's name, or a kept pet's id. */
  pet: string;
  perAgent: boolean;
  move: boolean;
  side: Side;
}
export const PREFS_DEFAULT: PetPrefs = { pet: 'none', perAgent: false, move: true, side: 'left' };
const KEY = 'lumen.pet';
const KEPT_KEY = 'lumen.pets.kept';

/** The kept prefs, every field checked (anything odd is the default's). */
export function readPrefs(raw: string | null): PetPrefs {
  let o: Record<string, unknown> = {};
  try {
    const v = raw ? JSON.parse(raw) : null;
    if (v && typeof v === 'object' && !Array.isArray(v)) o = v;
  } catch {
    /* a broken value: the defaults */
  }
  return {
    pet: typeof o.pet === 'string' && /^[a-z0-9-]{1,40}$/.test(o.pet) ? o.pet : PREFS_DEFAULT.pet,
    perAgent: typeof o.perAgent === 'boolean' ? o.perAgent : PREFS_DEFAULT.perAgent,
    move: typeof o.move === 'boolean' ? o.move : PREFS_DEFAULT.move,
    side: o.side === 'right' ? 'right' : 'left',
  };
}

function load(key: string): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
}
function store(key: string, v: string | null) {
  try {
    if (v === null) localStorage.removeItem(key);
    else localStorage.setItem(key, v);
  } catch {
    /* storage refused (a private window): it holds for this session */
  }
}

class Pets {
  prefs = $state<PetPrefs>(readPrefs(load(KEY)));
  /** The pets she keeps, by id. */
  kept = $state<PetKept[]>([]);
  /** The system asks for reduced motion. */
  reduce = $state(false);
  /** The window is hidden: every pet holds still. */
  hidden = $state(false);
  private app: App | null = null;
  private off: (() => void)[] = [];

  /** The pet shown in a box: none, a built-in one or a kept one (a kept pet not here yet is none until it comes). */
  get chosen(): string {
    const p = this.prefs.pet;
    if (p === 'none' || isBuiltIn(p) || this.kept.some((k) => k.pet.id === p)) return p;
    return 'none';
  }
  get on(): boolean {
    return this.chosen !== 'none';
  }
  /** It moves: Move is on and the system doesn't ask for less. */
  get moves(): boolean {
    return this.prefs.move && !this.reduce;
  }
  keptPet(id: string): PetFile | undefined {
    return this.kept.find((k) => k.pet.id === id)?.pet;
  }

  set(p: Partial<PetPrefs>) {
    this.prefs = { ...this.prefs, ...p };
    store(KEY, JSON.stringify(this.prefs));
  }

  /** Once per app: reduced motion, the window's visibility, and the kept pets with their events. */
  attach(app: App) {
    if (this.app === app) return;
    for (const f of this.off) f();
    this.off = [];
    this.app = app;
    if (typeof window !== 'undefined') {
      const mq = typeof matchMedia === 'function' ? matchMedia('(prefers-reduced-motion: reduce)') : null;
      this.reduce = !!mq?.matches;
      const onMq = (e: MediaQueryListEvent) => (this.reduce = e.matches);
      mq?.addEventListener?.('change', onMq);
      const onVis = () => (this.hidden = document.visibilityState === 'hidden');
      onVis();
      document.addEventListener('visibilitychange', onVis);
      this.off.push(() => mq?.removeEventListener?.('change', onMq), () => document.removeEventListener('visibilitychange', onVis));
    }
    this.off.push(
      app.engine.listen((f) => {
        if (f.event === 'pet') this.put(f.data.pet);
        else if (f.event === 'pet.gone') this.kept = this.kept.filter((k) => k.pet.id !== f.data.id);
      }),
    );
    // Her own pets are asked for only where one is the pet chosen (Settings asks when it opens): at None, nothing.
    if (this.prefs.pet !== 'none' && !isBuiltIn(this.prefs.pet)) void this.refresh();
  }

  /** The engine keeps them: feature `pets`. */
  get synced(): boolean {
    return !!this.app?.has('pets');
  }

  async refresh() {
    if (this.synced) {
      try {
        const r = await this.app!.engine.call('pet.list', {});
        this.kept = r.pets.filter((k) => !checkPet(k.pet).length);
        return;
      } catch {
        /* a guest, or an engine that refused: the ones kept here */
      }
    }
    try {
      const v = JSON.parse(load(KEPT_KEY) ?? '[]');
      this.kept = Array.isArray(v) ? v.filter((k) => k && !checkPet(k.pet).length) : [];
    } catch {
      this.kept = [];
    }
  }

  private put(k: PetKept) {
    if (checkPet(k.pet).length) return;
    const i = this.kept.findIndex((x) => x.pet.id === k.pet.id);
    this.kept = i < 0 ? [...this.kept, k].sort((a, b) => a.pet.name.localeCompare(b.pet.name)) : this.kept.map((x, j) => (j === i ? k : x));
  }

  /** Keeps a pet (refused when it fails the checks) and makes it the one shown. */
  async keep(pet: PetFile) {
    const why = checkPet(pet);
    if (why.length) throw new Error(why.join('; '));
    if (this.synced) this.put((await this.app!.engine.call('pet.save', { pet })).pet);
    else {
      this.put({ pet, savedAt: Date.now() });
      store(KEPT_KEY, JSON.stringify(this.kept));
    }
    this.set({ pet: pet.id });
  }

  async remove(id: string) {
    if (this.synced) await this.app!.engine.call('pet.delete', { id });
    this.kept = this.kept.filter((k) => k.pet.id !== id);
    if (!this.synced) store(KEPT_KEY, JSON.stringify(this.kept));
    if (this.prefs.pet === id) this.set({ pet: 'none' });
  }
}

export const pets = new Pets();
// The checkers' handle (checks/r24pets.mjs), as theme/looks.svelte.ts gives __lumenLooks.
if (typeof window !== 'undefined') (window as unknown as { __lumenPets?: Pets }).__lumenPets = pets;
