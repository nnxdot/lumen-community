// Round 16, lane ghlinks: the words of a path a reply names (its menu, and Run asked first).
export const WPA = {
  openInFiles: 'Open in Files',
  showInFolder: (os: string) => (os === 'mac' ? 'Show in Finder' : os === 'windows' ? 'Show in File Explorer' : 'Show in folder'),
  openWithSystem: 'Open with the system',
  run: 'Run…',
  copyPath: 'Copy path',
  copied: 'Copied the path.',
  path: 'Path',
  runAsk: (name: string) => `Run ${name}?`,
  runText: (path: string, where: string) => `${path} runs on ${where} as you, with everything you can reach there. Run it only if you know what it does.`,
  runKey: 'Run',
  ran: (name: string) => `Started ${name}.`,
  notHere: "That path isn't on this computer any more.",
};
