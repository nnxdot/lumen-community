// Words for a machine's dot (POLISH.md 78, reports/R5-P3.md): its state with the reason, as the dot's tooltip and
// its name for a screen reader. The engine reports only online or not, so the reason is what that means here.
import type { Machine } from './protocol/types';

export const machineState = (m: Machine) => (m.online ? (m.self ? 'Online: this computer' : 'Online: Lumen reaches it') : m.self ? 'Offline: its engine is not running' : 'Offline: Lumen cannot reach it now');
