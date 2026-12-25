// Round 26 (Cloud's Open, items 40 and 41): Settings → Agents opened on one computer of the set (a cloud server's
// row asks for its own), read once by Agents.svelte when it opens.
export const agentsWant = $state<{ machine: string | null }>({ machine: null });
