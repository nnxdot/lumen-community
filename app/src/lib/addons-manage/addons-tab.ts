// Round 19, lane addons-manage: Settings' Add-ons section, its name, its line and the words Search settings finds,
// added to Settings' own tables when Settings first loads, as Import's are (import/import-tab.ts), so nothing of it is
// in the first script.
import { FIND, WS } from '../words-settings';
import { WAD } from './words';
import { WB } from '../words-r26-boat';

WS.tabs.addons = WAD.tab;
WS.lines.addons = WAD.line;
// Round 26, at the merge (lane boat's need): the built-in Boat add-on's row is found by its own words.
FIND.addons = [...WAD.find, [WB.name, WB.find.join(' ')]];
