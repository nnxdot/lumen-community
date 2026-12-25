// The MockEngine's `gh.status` (GITHUB.md), apart from the rest of github.ts: Settings → Devices asks it as it opens,
// and needs none of the rest (round 9, lane fix: Devices' own part was over its cap). github.ts uses the same.
import type * as G from '../../protocol/types-github';
import type { World } from './world';

/** What the demo keeps of GitHub on this computer (github.ts fills the repositories). */
export interface GhState {
  signIn?: G.GhSignIn;
  signedIn: boolean;
  /** Signed out by gh.signOut (the computer's gh as a whole; a project's own gh state is round 2's demo). */
  out?: boolean;
}

export function ghStatus(w: World): G.GhStatus {
  const g = (w as World & { github?: GhState }).github;
  const ready = !g?.out;
  // Round 15: the demo's computer is signed in with Lumen's own sign-in.
  return { gh: ready ? 'ready' : 'signed-out', ...(ready ? { login: 'sam', via: 'lumen' as const } : {}), ...(g?.signIn ? { signIn: structuredClone(g.signIn) } : {}) };
}
