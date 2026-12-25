// The highlighter (highlight.ts) is fetched the first time a coloured line is shown, never with the first script.
// Until it lands, code is drawn plain; then each line on screen takes its colours once.
import type * as H from './highlight';

class Syn {
  h = $state.raw<typeof H | null>(null);
  private p: Promise<void> | null = null;
  load() {
    this.p ??= import('./highlight').then((m) => {
      this.h = m;
    });
    return this.p;
  }
}
export const syn = new Syn();
