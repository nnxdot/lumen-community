// Settings' Import section (IMPORT.md, r14-import): its name, its line under the name and the words Search settings
// finds, added to Settings' own tables when Settings first loads (SettingsDialog, Settings), as Health's are, so
// nothing of it is in the first script.
import { FIND, WS } from '../words-settings';
import './import-tab.css';

WS.tabs.import = 'Import';
WS.lines.import = "Threads from old Lumen, T3 Code and your agents' own histories on this computer.";
FIND.import = [
  ['Import all', 'import all bring in claude code codex t3 code old lumen'],
  ['Import', 'import threads history bring in'],
  ['Old Lumen', 'lumen 1 old threads'],
  ['T3 Code', 't3 code threads'],
  ['Claude Code', 'claude sessions history'],
  ['Codex', 'codex sessions rollout history'],
  ['OpenCode', 'opencode sessions history'],
  ['Pi', 'pi sessions history'],
];
