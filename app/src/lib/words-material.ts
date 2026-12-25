// The words of the window's material (round 12, lane mica; docs/reports/R12-MICA.md). The same rules as words.ts: plain
// words, sentence case, whole sentences, no dashes or brackets as punctuation, straight quotes, no emoji.

export const WM = {
  translucent: 'Translucency',
  /** Under the switch: what it does, on each system. */
  help: (os: string) => (os === 'mac' ? "Translucent areas show what is behind the window, as a Mac's own sidebars do." : "Translucent areas take the desktop's colour, as Windows 11's own apps do."),
  /** While the system has transparency turned off, the switch is kept but does nothing. */
  systemOff: (os: string) => (os === 'mac' ? 'Off while Reduce transparency is on in System Settings.' : "Unavailable. Check Windows Transparency effects, energy saver and contrast settings."),
};
