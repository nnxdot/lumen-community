import { liveAccent } from './live-accent';
import type { UpdateChannel } from '../protocol/types';

export interface LivePayload {
  aboutLines?: number | null;
  accentLight?: string | null;
  accentDark?: string | null;
  motion?: string | null;
  aboutNote?: string | null;
  feedbackHint?: string | null;
}

export interface DeviceRelease {
  build: number;
  channel: UpdateChannel;
  device: string;
  destination: string | null;
  enabled: boolean;
  issue?: string | null;
  release?: { build: number; notes: string } | null;
  view: {
    active: { revision: number; notes: string; payload: LivePayload } | null;
    previous: number | null;
    highest: number;
    rolledBack: boolean;
  } | null;
}

// Restrict styling to the default theme, keeping explicit accent and reduced motion choices.
export function liveCss(payload?: LivePayload) {
  if (!payload) return '';
  const root = ':root:is([data-look="lumen"],:not([data-look]))';
  const rules: string[] = [];
  for (const [mode, value] of [['light', payload.accentLight], ['dark', payload.accentDark]] as const) {
    const tokens = value && liveAccent(value, mode);
    if (tokens) rules.push(`${root}:not([data-accent]):not([data-accent-chosen])[data-mode="${mode}"]{${tokens}}`);
  }
  const ease = payload.motion;
  if (ease && ['linear', 'ease-out', 'ease-in-out'].includes(ease)) {
    rules.push(`@media (prefers-reduced-motion:no-preference){${root}[data-effects="full"]{--ease-out:${ease}}}`);
  }
  return rules.join('\n');
}

export function feedback(device: DeviceRelease, message: string) {
  if (device.channel !== 'beta' || !message.trim() || message.length > 4000) return null;
  return {
    channel: device.channel,
    build: device.build,
    revision: device.view?.active?.revision ?? 0,
    device: device.device,
    message: message.trim(),
  };
}
