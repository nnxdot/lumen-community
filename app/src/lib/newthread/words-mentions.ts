// r20-mentions: the words of a model or project named with "@" (mention-kinds.ts).
export const WMN = {
  threads: 'Threads',
  bots: 'Bots',
  models: 'Models',
  projects: 'Projects',
  files: 'Files',
  project: 'Project',
  another: 'another computer',
  onComputer: (computer: string) => `On ${computer}`,
  asks: (model: string) => `Asks ${model} as a helper`,
  reads: (project: string) => `Lets the agent read ${project}`,
  notHere: (computer: string) => `On ${computer}, can't be read from here`,
  gone: (project: string) => `No project called ${project} now`,
  /** Under the message box while it names any: the rule, said once. */
  helpersOnly: 'Only the helpers get this message.',
  helpersToo: 'Your agent gets it too, and Lumen tells it about the helpers.',
  chipsLabel: 'What this message names',
} as const;
