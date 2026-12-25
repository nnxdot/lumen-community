// Round 15 (item 3): how GitHub's sign-in ended, said in words on every device (SignInCard). The engine says why
// (GhSignIn.why) where gh's own words tell: told no on GitHub's page, the code ran out, GitHub out of reach.
export const WS = {
  denied: "You said no on GitHub's page, so nothing was signed in. Try again if you didn't mean to.",
  expired: "The code expired before you said yes on GitHub's page. Try again for a new code.",
  network: "GitHub couldn't be reached, so the sign-in stopped. Check the computer's connection to the internet, then try again.",
  ghSaid: 'In detail',
  // Round 15, lane github: Lumen signs in to GitHub itself, with Lumen's own GitHub app.
  viaLumen: "With Lumen's own sign-in, kept in this computer's keystore.",
  viaGh: (where: string) => `Through gh's own sign-in on ${where}.`,
  useLumen: "Use Lumen's own sign-in",
  signOutGh: 'Sign gh out of GitHub',
  noGh: "gh isn't installed there. Pull requests, issues and gists need it, and it comes from cli.github.com. Pushing works without it.",
  revoke: "Signing out deletes the sign-in here. To take Lumen's access away on GitHub too, go to github.com/settings/applications.",
};
