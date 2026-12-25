// Round 19, lane addons-screens: the shapes of ADDONS.md §3 and §4 this lane reads, now lane addons-core's own
// (`../types.ts`, the mirror of lumen-proto) under the names this lane used (joined at merge).
import type { AddonEvents, AddonInfo, AddonOn, AddonOrigin, AddonPartInfo, AddonPartKind, AddonPermissions, AddonTone } from '../types';
export type { AddonInfo } from '../types';
export type Device = Exclude<AddonOn, 'all'>;
export type On = AddonOn;
export type Tone = AddonTone;
export type Origin = AddonOrigin;
export type PartKind = AddonPartKind;
export type Permissions = AddonPermissions;
export type PartInfo = AddonPartInfo;
/** Events of §4 this lane listens to. */
export type BadgeEvent = AddonEvents['addon.badge'] & { partId?: string };
export type UsageEvent = AddonEvents['addon.usage'];
export type SayEvent = AddonEvents['addon.say'];
/** Whether an add-on is switched off on one device (`AddonInfo.devices`: `{name, on}` per device). */
export const offOn = (a: Pick<AddonInfo, 'devices'>, device: string | null | undefined) => !!device && a.devices?.[device]?.on === false;
