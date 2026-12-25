const key = 'lumen.composer.options.v1';
const defaults = { undo: false, predict: false, aiPredict: false, rich: true };
function load() {
  try {
    const v = JSON.parse(localStorage.getItem(key) ?? '{}');
    return { undo: v.undo === true, predict: v.predict === true, aiPredict: v.predict === true && v.aiPredict === true, rich: v.rich !== false };
  } catch {
    return defaults;
  }
}
export const options = $state(load());
export function setOption(name: keyof typeof options, enabled: boolean) {
  options[name] = enabled;
  if (name === 'predict' && !enabled) options.aiPredict = false;
  if (name === 'aiPredict' && enabled) options.predict = true;
  try { localStorage.setItem(key, JSON.stringify(options)); } catch { /* Session only. */ }
}

export const aiLabel = 'AI follow-up suggestions';
export const aiHint = 'Use Codex or Claude after replies on this device. Suggestions may count toward your plan. Typing stays local.';

export function predictionRequest() {
  return options.predict && options.aiPredict ? { promptSuggestion: true } : {};
}
