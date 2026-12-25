// r16-opencode: the words of a queued message's key for an agent that cannot be told while it works, and of what a
// working reply waits on as its agent says (OpenCode's retry status, a long silence). docs/reports/R16-OPENCODE.md.

const secs = (ms: number) => Math.max(0, Math.round(ms / 1000));
const plural = (n: number, one: string) => `${n} ${n === 1 ? one : one + 's'}`;

export const WOC = {
  stopAndSend: 'Stop and send',
  stopAndSendTip: (agent: string) => `${agent} can't read a message while it works. This stops its reply and sends this message now.`,
  stopped: (agent: string) => `Stopped. ${agent} reads it now.`,
  /** "GLM-5.3-Flash is busy, trying again in 12 seconds, attempt 3". */
  retry: (model: string, msToNext: number | undefined, attempt: number | undefined) => {
    const when = msToNext === undefined ? 'trying again' : secs(msToNext) > 0 ? `trying again in ${plural(secs(msToNext), 'second')}` : 'trying again now';
    return `${model} is busy, ${when}${attempt ? `, attempt ${attempt}` : ''}`;
  },
  /** A long silence: "Nothing from OpenCode for 2 minutes". */
  quiet: (agent: string, ms: number) => {
    const s = secs(ms);
    return `Nothing from ${agent} for ${s < 60 ? plural(s, 'second') : plural(Math.round(s / 60), 'minute')}`;
  },
  /** What the agent itself said it waits on. */
  says: (agent: string, words: string) => `${agent}: ${words}`,
  tryModel: 'Try another model',
  tryModelTip: 'Stops this reply and opens the model menu, so you can send again with another model.',
};
