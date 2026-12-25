// A project's GitHub words in Settings → Projects and the Repository entry point (lane github, SHELL-49), apart from
// the rest of words-git.ts so Settings does not carry them all (round 9, lane fix). words-git.ts spreads them into WG.
export const WGP = {
  repoSetting: 'GitHub repository',
  repoSettingHint: "owner/name. Leave it empty to use the remote's.",
  repoSettingFrom: (r: string) => `From its remote: ${r}`,
  repoBad: 'Write it as owner/name, such as acme/lumen.',
  repoSaved: 'Saved.',
  saveKey: 'Save',
  openRepo: 'Repository',
  openRepoTip: 'Branches, history, pull requests and issues',
};
