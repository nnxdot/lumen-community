// Round 16, lane ghlinks: the words of a GitHub link opened in Lumen (its pane, page and window), its menu, and the
// setting in Settings → General.
export const WGL = {
  // The setting.
  head: 'GitHub links',
  label: 'GitHub links open',
  inLumen: 'In Lumen',
  inBrowser: 'In the browser',
  /** `how`: a Mac's ⌘-click, a PC's Ctrl-click, or a finger's long press. */
  help: (how: 'mac' | 'pc' | 'touch') =>
    `An issue, a pull request, a commit or a repository on GitHub, from any message or page. ${how === 'touch' ? "A long press on the link offers the browser" : `${how === 'mac' ? '⌘' : 'Ctrl'}-click, or the link's menu, opens it in the browser`} either way.`,
  // The link's menu.
  openInLumen: 'Open in Lumen',
  openInBrowser: 'Open in browser',
  copyLink: 'Copy link',
  // The page's head.
  github: 'GitHub',
  back: 'Back',
  close: 'Close',
  newWindow: 'Open in a new window',
  inRepository: 'Open in Repository',
  copied: 'Copied the link.',
  resize: 'Resize the GitHub pane',
  // What a page can't show.
  reading: 'Reading…',
  missing: (where: string) => `gh isn't installed on ${where}, and Lumen reads issues and pull requests through it. Open it in the browser, or install gh there.`,
  cantSee: (where: string) => `GitHub didn't show this to the account signed in on ${where}. The repository may be private to another account, or not there at all.`,
  inDetail: 'In detail',
  signIn: 'Sign in to GitHub',
  tryAgain: 'Try again',
  // Where a page shows the repository instead.
  commitAway: (sha: string) => `Commit ${sha.slice(0, 7)} is on GitHub. Lumen shows a commit's own page for this computer's projects; here is its repository.`,
  commitMissing: (sha: string) => `Commit ${sha.slice(0, 7)} isn't in this computer's copy of the project yet. Fetch it, or open it in the browser.`,
  fileAway: (path: string, ref: string) => `${path} at ${ref} is on GitHub; here is its repository.`,
  treeAway: (ref: string) => `The branch or tag ${ref} is on GitHub; here is its repository.`,
};
