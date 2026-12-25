// Round 23 (lane inbox, Sam's picks 1, 3, 4, 6, 9, 10, 12 of the Inbox polish drawing): the words of the list's
// rows, its density switch, its Pinned group and the "Name new threads" setting.
import type { StepKind } from "./protocol/types";

export const WI = {
  pinned: "Pinned",
  density: "List",
  comfortable: "Comfortable",
  compact: "Compact",
  comfortableHelp: "Two lines a thread",
  compactHelp: "One line a thread",
  swipePin: "Pin",
  swipeUnpin: "Unpin",
  nameThreads: "Name new threads",
  nameThreadsHelp:
    "After its first reply, its own agent gives a thread a short title in plain words. What you typed stays as the first message; a title you set is never changed.",
  unread: "Unread",
} as const;

/** The state words a row leaves out (Sam's 1, "Finished threads go quiet"): a finished or done row shows its last
 *  line alone. Every state that needs her or is going keeps its word: asks to run, asks you, failed, ready for review,
 *  working, stopped. */
export const QUIET_KINDS = new Set(["finished", "done"]);

const base = (p: string) =>
  p
    .replace(/[\\/]+$/, "")
    .split(/[\\/]/)
    .pop() || p;
const host = (u: string) => {
  try {
    return new URL(u).host || u;
  } catch {
    return u;
  }
};
// A command that runs tests, said as "Running tests" (Sam's 10): the common runners by their own words.
const TESTS =
  /(^|[\s/])(vitest|jest|pytest|mocha|rspec|phpunit|ctest|tox|nox)(\s|$)|\b(cargo|go|npm|pnpm|yarn|bun|deno|dotnet|swift|mix|gradle|gradlew|mvn|make|uv run pytest)\s+(run\s+)?test\b|:\w*[Tt]est\b|\btest_\w+\.py\b|\bunittest\b/;

/** A working row's step in words (Sam's 10): what the agent does now, from the kind of the step the engine says runs
 *  (`attention.step`) and its command, path or title (`attention.detail`). */
export function stepNow(
  step: StepKind,
  detail: string,
): { word: string; rest: string; mono: boolean } {
  const d = detail.trim();
  switch (step) {
    case "run":
      return TESTS.test(d)
        ? { word: "Running tests", rest: d, mono: true }
        : { word: "Running", rest: d, mono: true };
    case "edit":
      return { word: "Editing", rest: base(d), mono: false };
    case "write":
      return { word: "Writing", rest: base(d), mono: false };
    case "read":
      return { word: "Reading", rest: base(d), mono: false };
    case "search":
      return { word: "Searching", rest: d, mono: false };
    case "fetch":
      return { word: "Fetching", rest: host(d), mono: false };
    case "think":
      return { word: "Thinking", rest: "", mono: false };
    case "agent":
      return { word: "Helper at work", rest: d, mono: false };
    default:
      return { word: "Using", rest: d, mono: false };
  }
}
