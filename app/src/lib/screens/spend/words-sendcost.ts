// The words of the cost line over the message box (SendCost.svelte). A module of its own so the box doesn't load
// Spending's words.
export const WSC = {
  about: (usd: string, n: number) => `About ${usd} for this reply, from ${n} recent ${n === 1 ? 'reply' : 'replies'} like it`,
  tip: 'What the last replies like this one cost, as the agent reported. A guess, not a price.',
  spending: 'Spending',
};
