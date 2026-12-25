// PROJECTS.md: the words Settings, Projects shows of a project's parts (where new projects go, and its menu's items),
// apart from the sheets' so Settings carries only these.
export const WPJH = {
  homeHead: 'Save new projects under',
  homeUnavailable: 'Folder unavailable',
  homeReadOnly: (name: string) => `Change this folder in Lumen on ${name}.`,
  homeHelp: 'New folders and cloned repositories go here.',
  homeUnset: 'Not chosen yet',
  homeChoose: 'Choose…',
  homeChange: 'Change…',
  homePick: 'Where should new projects go?',
  homeSaved: (f: string) => `New projects go in ${f}.`,
  scripts: 'Scripts',
  allowed: 'Always allowed',
  cloneOrNew: 'Clone or new folder',
  savePath: 'Save',
  pathPh: '/Users/you/Developer',
  pathPhWin: 'C:\\Users\\you\\Developer',
} as const;
