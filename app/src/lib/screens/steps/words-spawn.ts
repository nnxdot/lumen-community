// r19-spawn: the words of a helper agent Lumen started for a thread's agent (`spawn_agent`), shown as a card in the
// reply that started it. Loaded with the card.
export const WSP = {
  open: 'Open',
  panel: 'Subagents',
  openThread: (job: string) => `Open side thread for ${job}`,
  answer: 'Answer',
  stop: 'Stop',
  stopName: (name: string) => `Stop ${name}`,
  waits: 'Waits for you',
  asksRun: (what: string) => `asks to run ${what}`,
  asks: 'asks to go on',
  helperOf: (agent: string) => `${agent}, a helper`,
  helperAsks: (agent: string) => `${agent} asks to go on`,
  placeholder: (agent: string) => `Message ${agent}`,
  sideAsksText: 'Allow or deny it here, as in any thread.',
};
