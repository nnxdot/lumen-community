// Settings' Health section (HEALTH.md): its name, its line under the name, its tile and the words Search settings
// finds, added to Settings' own tables when Settings first loads (SettingsDialog, Settings), so nothing of it is in
// the first script.
import { FIND, WS } from '../../words-settings';
import { FIND_HEALTH } from './words-health';
import './icons-health';
import './health-tab.css';

WS.tabs.health = 'Health';
WS.lines.health = 'Check Lumen and repair it, backups, a report, and lumen in a terminal.';
FIND.health = FIND_HEALTH;
