// Round 13 (lane phone, 6): every sheet a phone or a Fold raises closes with Android's Back, as it does by a swipe and
// a tap beside it. A sheet holds Back while it shows (phone/gesture.ts's sheet does it for each): Back closes the last
// one held first, and each counts as a step in the history the system's Back walks (app.depth).
const stack: (() => void)[] = [];
export const backHeld = $state({ n: 0 });

/** Back closes this while it is held; returns the release. */
export function holdBack(close: () => void) {
  const f = () => close();
  stack.push(f);
  backHeld.n = stack.length;
  return () => {
    const i = stack.lastIndexOf(f);
    if (i >= 0) stack.splice(i, 1);
    backHeld.n = stack.length;
  };
}

/** Closes the last sheet that holds Back; false when none does. */
export function backToHeld() {
  const f = stack.at(-1);
  if (!f) return false;
  f();
  return true;
}
