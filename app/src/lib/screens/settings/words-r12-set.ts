// r12-settings: the words of Settings' pages.
export const WR12 = {
  back: (to: string) => `Back to ${to}`,
  backShort: 'Back',
  close: 'Close Settings',
};

/** r12-settings: an agent's state while its sign-in is read, and its plan's line. */
export const WR12A = {
  checking: 'Checking…',
  planIs: 'Plan: ',
  planTip: (name: string) => `Your ${name} plan, as ${name} reports it`,
};
