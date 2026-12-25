// Round 16 (recover): the words of what the app says when one part of it couldn't be drawn, and in Health.
export const WRC = {
  partFailed: "This part didn't load.",
  partFailedText: 'The rest of Lumen works. Try again loads only this part.',
  tryAgain: 'Try again',
  copyDetails: 'Copy details',
  copied: 'Details copied',
  recoveredHead: 'Recovered by itself',
  recoveredLine: "What Lumen fixed by itself in this device's app and in the engine, and when.",
  recoveredNone: 'Nothing yet.',
  // As the crash records name them (words-health.ts).
  here: 'This app',
  engine: 'The engine',
  clear: 'Clear the list',
  showAll: (n: number) => `Show all ${n}`,
  partDidnt: (name: string, why: string) => `${name} couldn't be drawn. The reason: ${why}. A notice showed in its place, and the rest of Lumen kept working.`,
  waiting: "Reading Lumen's health…",
  readAgain: 'Try again',
} as const;
