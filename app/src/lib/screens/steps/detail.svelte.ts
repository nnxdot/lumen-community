// Display only the summaries the provider has sent with its steps. This preference
// belongs to the device reading the thread and doesn't change the model's effort.
const key = 'lumen.showThinking';
export const thinkingLabel = 'Show thinking details';
export const thinkingHelp = 'Expand thinking summaries as the agent shares them. Some agents only report time.';
function read() {
  try { return localStorage.getItem(key) === '1'; } catch { return false; }
}
export const thinkingDetails = $state({ on: read() });
export function toggleThinking() {
  thinkingDetails.on = !thinkingDetails.on;
  try { localStorage.setItem(key, thinkingDetails.on ? '1' : '0'); } catch { /* In memory for this session. */ }
}
