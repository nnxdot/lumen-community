// Round 19, lane addons-manage: the shapes of ADDONS.md §3 and §4 this lane draws, now lane addons-core's own
// (`../addons/types.ts`, the mirror of lumen-proto) under the names this lane used (joined at merge).
import type { AddonCredit, AddonInfo as CoreInfo, AddonOn, AddonOrigin, AddonPartInfo, AddonPartKind, AddonPermissions } from '../addons/types';
export type { AddonPending } from '../addons/types';

export type Origin = AddonOrigin;
export type Device = Exclude<AddonOn, 'all'>;
export type On = AddonOn;
export type PartKind = AddonPartKind;
export type Credit = AddonCredit;
export type FileGrant = NonNullable<AddonPermissions['files']>[number];
export type Permissions = AddonPermissions;
export type PermissionKey = keyof Permissions;
export type PartInfo = AddonPartInfo;
export type AddonInfo = CoreInfo;

/** `addons.list`'s reply: `device` is the calling device's own id. */
export interface AddonsList {
  addons: AddonInfo[];
  device?: string;
}

/** An example Lumen ships (`addons.examples`), as Settings → Add-ons offers it. */
export type AddonExample = Pick<AddonInfo, 'id' | 'name' | 'version'> & Partial<AddonInfo> & { installed?: boolean };

/** A part's `on`, with core's left-out `["all"]` written out. */
export const onOf = (p: { on?: On[] }): On[] => (p.on?.length ? p.on : ['all']);
