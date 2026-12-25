// Round 26, lane boat: an add-on Lumen carries itself (the engine's `boat/mod.rs`, `kept_built_in`): Boat sandboxes,
// Lumen's own and made on this computer. It is turned off, never removed, exported or replaced.
import type { AddonInfo } from './standin';
import { BOAT_ADDON_ID } from '../protocol/types-boat';

export const builtIn = (a: Pick<AddonInfo, 'id' | 'origin' | 'author'>) => a.id === BOAT_ADDON_ID && a.origin === 'mine' && a.author === 'Lumen';
