// Display preferences stay with this device. Never suppress an offline warning or a decision.
const key = 'lumen.thread.fields';
const defaults = { project: true, state: true, agent: true, model: true, machine: true, branch: true, pr: true, tags: false };
export type Field = keyof typeof defaults;
export const fields = $state({ ...defaults });
try {
  const saved = JSON.parse(localStorage.getItem(key) ?? '{}');
  for (const k of Object.keys(defaults) as Field[]) if (typeof saved[k] === 'boolean') fields[k] = saved[k];
} catch { /* use the defaults */ }
export function toggleField(k: Field) {
  fields[k] = !fields[k];
  try { localStorage.setItem(key, JSON.stringify(fields)); } catch { /* session only */ }
}
