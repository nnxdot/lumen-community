// Round 23, settings, lane look: the words of the Appearance pane as the drawings have it (r23-settings index.html,
// "Appearance", and polish.html 1 to 4). The rest of the pane keeps its own words files (words-r9, theme/words,
// dots/words, words-effects-settings, words-material).
export const WL = {
  mode: 'Mode',
  looks: 'Looks',
  // The look cards (polish 1).
  inUse: 'in use',
  useIt: 'Use it',
  copyAsYours: 'Copy as your own',
  ownLook: 'Your own look…',
  ownFrom: (name: string) => `from ${name}`,
  ownOpen: 'Your own look',
  ownClose: 'Close',
  showAll: (n: number) => `Show all ${n} looks`,
  ownSub: (name: string) => `Changes here are kept as your own look, "${name}". The look you started from stays as it was.`,
  lookOwn: "The look's own",
  // Accent (polish 2): what it colours.
  accentSample: 'What the accent colours',
  sampleKey: 'Send',
  sampleLink: 'a link',
  // Motion (polish 3).
  motion: 'Motion',
  motionReduced: 'Your system asks for less motion, so nothing moves.',
  // Background (polish 3).
  bgHelp: 'Choose a pattern or picture.',
  // Text (polish 4).
  text: 'Text',
  textSize: 'Text size',
  textHelp: 'What you and the agents write in a thread',
  codeSize: 'Code size',
  typeface: 'Typeface',
  typefaceHelp: 'For what is written in a thread',
  smaller: 'Smaller',
  larger: 'Larger',
  sampleText: 'The retry now waits longer each time, up to 30 seconds.',
  sampleCode: 'min(base * 2 ** n, cap)',
};
