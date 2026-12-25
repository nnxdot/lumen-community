// Round 19 (addons-phone): the shapes of ADDONS.md §4 this lane reads, now lane addons-core's own (`../addons/types.ts`;
// joined at merge).
import type { AddonOn, AddonPart } from '../addons/types';
export type { AddonInfo, AddonOrigin, AddonPartInfo } from '../addons/types';
export type AddonDevice = Exclude<AddonOn, 'all'>;
/** A part of the manifest (`addon.json`, §3.1), for the fields `AddonInfo` doesn't carry. */
export type ManifestPart = AddonPart;
