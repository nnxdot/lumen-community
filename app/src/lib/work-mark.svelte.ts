// Round 25, lane fix (Sam: "can u remove this line under each individual working thread when we already have a thing
// on the icon? … or let users pick 1 or the other"): how a working thread shows in the lists, one or the other, never
// both. `glow`: the comet round the row's picture (ui/Comet.svelte), the default. `line`: a line along the row's foot
// (ui/Beam.svelte's `line`; under a look whose material is the oil, the oil's strip, phosphor/phosphor.css) and no
// comet. A preference of this device, kept as the effects are: in the browser's storage, read before the first paint
// by static/accent.js, and on the root as `data-work-mark` so styles follow it with no script. Reduced motion and
// Effects: Off hold either still, as they always did.
export const WORK_MARKS = ['glow', 'line'] as const;
export type WorkMark = (typeof WORK_MARKS)[number];
const KEY = 'lumen.workMark';

export const isWorkMark = (m: unknown): m is WorkMark => typeof m === 'string' && (WORK_MARKS as readonly string[]).includes(m);

function kept(): WorkMark {
  try {
    const m = localStorage.getItem(KEY);
    return isWorkMark(m) ? m : 'glow';
  } catch {
    return 'glow';
  }
}

function mark(m: WorkMark) {
  if (typeof document === 'undefined') return;
  document.documentElement.setAttribute('data-work-mark', m);
}

class WorkMarkState {
  chosen = $state<WorkMark>(kept());
  /** A working row draws its line (and no glow round its picture). */
  get line(): boolean {
    return this.chosen === 'line';
  }
}
export const workMark = new WorkMarkState();
mark(workMark.chosen);

/** She chose: on the page at once, then kept (Glow, the default, keeps nothing). */
export function setWorkMark(m: WorkMark) {
  workMark.chosen = m;
  mark(m);
  try {
    if (m === 'glow') localStorage.removeItem(KEY);
    else localStorage.setItem(KEY, m);
  } catch {
    /* storage refused (a private window): the page still follows it */
  }
}
