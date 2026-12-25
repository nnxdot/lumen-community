// Round 9, lane cards: the cards a computer's first script does not carry, loaded the first time one is shown (the
// question and secret cards, an edit's change, a failure's kind, the plan with the Markdown renderer). A phone and a
// Fold load with their own layout, which holds them already.
import type { Component } from 'svelte';

class Later {
  c = $state.raw<Component<any> | null>(null);
  private p: Promise<void> | null = null;
  constructor(private load: () => Promise<{ default: Component<any> }>) {}
  get() {
    this.p ??= this.load().then((m) => {
      this.c = m.default;
    });
    return this.p;
  }
}
export const QuestionCardL = new Later(() => import('./QuestionCard.svelte'));
export const SecretCardL = new Later(() => import('./SecretCard.svelte'));
export const AskDiffL = new Later(() => import('./AskDiff.svelte'));
export const FailFixL = new Later(() => import('./FailFix.svelte'));
export const PlanCardL = new Later(() => import('./PlanCard.svelte'));
/** The cards' actions (questions, plan, secret), for the keys that reach them before a card loaded. */
export const cardsState = () => import('./qstate.svelte');
