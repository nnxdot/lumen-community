// Whether the last thing the person did was a key: a menu a key opens appears at once (UI-RULES.md rule 9, nothing a
// key causes moves), a menu a pointer opens grows from its trigger.
// r12-settings: also on the root as `data-input="key"` (written only when it changes), so a dialog a key opens has no
// entrance either (styles/r12-dialogs.css).
let key = false;
if (typeof window !== 'undefined') {
  const set = (k: boolean) => {
    if (k === key) return;
    key = k;
    if (k) document.documentElement.dataset.input = 'key';
    else delete document.documentElement.dataset.input;
  };
  window.addEventListener('keydown', () => set(true), true);
  window.addEventListener('pointerdown', () => set(false), true);
}
export const byKey = () => key;
