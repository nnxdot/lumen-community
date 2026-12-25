import { vi } from 'vitest';

// Advance the mock engine's timers and promise callbacks, retaining each
// original deadline. Check the condition at every step, including time zero.
export async function waitOnClock(check: () => void, { timeout = 1000 } = {}) {
  for (let elapsed = 0; ; elapsed += 25) {
    try {
      check();
      return;
    } catch (error) {
      if (elapsed >= timeout) throw error;
    }
    await vi.advanceTimersByTimeAsync(Math.min(25, timeout - elapsed));
  }
}
