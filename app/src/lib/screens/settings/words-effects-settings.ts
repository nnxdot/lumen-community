// The Effects setting's words (POLISH.md 79), loaded with Settings.
import type { Effects } from '../../effects.svelte';

export const WE = {
  effects: 'Effects',
  help: 'How much moves while an agent works',
  names: { off: 'Off', calm: 'Calm', full: 'Full' } satisfies Record<Effects, string>,
  /** One line for each, the row's help for the one chosen (the General drawing: one line at most) and each key's
   *  tooltip. */
  does: {
    off: 'Nothing moves. A working agent shows as a still edge in the accent.',
    calm: 'One soft light round the message box while an agent works or a request waits.',
    full: 'A stronger light, and the working words shimmer.',
  } satisfies Record<Effects, string>,
  reduced: 'Your system asks for less motion, so nothing moves whatever is chosen here.',
};
