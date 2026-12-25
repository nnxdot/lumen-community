// Round 28 (lane review, Sam's 111; docs/reports/R28-REVIEW.md): the Review page's rows (screens/review/rows.ts), what
// needs her and in which order, the words an agent gets, and the MockEngine's board read by the protocol's checks.
import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { fixMessage, lists, placeOf } from "../src/lib/screens/review/rows";
import type { ReviewBoard } from "../src/lib/protocol/types-review";
import { check } from "../src/lib/protocol/schema";
import { REVIEW_BOARD_METHODS } from "../src/lib/protocol/schema-review";
import { MockEngine, ROUND2 } from "../src/lib/engine/mock/MockEngine";
import { world } from "../src/lib/engine/mock/sets";

const now = 1_800_000_000_000;
const H = 3_600_000;
const pr = (n: number, o: Record<string, unknown>) => ({ repo: "sam/relay", why: "other", number: n, title: `PR ${n}`, state: "open", author: "ann", head: "b", base: "main", at: now - n * H, url: `https://github.com/sam/relay/pull/${n}`, checks: "passing", review: "required", comments: 0, add: 1, del: 0, ...o });
const board: ReviewBoard = {
  at: now,
  login: "sam",
  repos: [{ repo: "sam/relay", health: "failing", branch: "main" }, { repo: "sam/site", health: "passing" }],
  prs: [
    pr(48, { why: "agent", checks: "failing", threadId: "t-codex", failing: [{ name: "test / signer", state: "failing" }, { name: "lint", state: "failing" }] }),
    pr(50, { why: "asked" }),
    pr(51, { why: "mine", review: "changes" }),
    pr(52, { why: "mine", review: "approved" }),
    pr(53, { why: "other", checks: "pending" }),
    pr(54, { why: "mine", state: "draft", checks: "failing" }),
  ] as ReviewBoard["prs"],
  issues: [
    { repo: "sam/site", number: 27, title: "Pricing toggle forgets yearly", open: true, author: "dee", at: now - H, url: "https://github.com/sam/site/issues/27", comments: 0 },
    { repo: "sam/site", number: 22, title: "Dark mode for the footer", open: true, author: "dee", at: now - 2 * H, url: "https://github.com/sam/site/issues/22", comments: 0, threadId: "t-claude" },
  ],
  alerts: [
    { repo: "sam/site", kind: "dependabot", number: 7, title: "path traversal in the dev server", level: "high", package: "vite", range: "< 7.0.6", fixedIn: "7.0.6", path: "package.json", url: "https://github.com/sam/site/security/dependabot/7", at: now - 3 * H },
    { repo: "sam/relay", kind: "secret", number: 1, title: "Last.fm API Key", level: "none", url: "https://github.com/sam/relay/security/secret-scanning/1", at: now - 5 * H },
    { repo: "sam/relay", kind: "dependabot", number: 3, title: "esbuild: dev server CORS", level: "low", package: "esbuild", url: "https://github.com/sam/relay/security/dependabot/3", at: now - 9 * H },
  ],
};
const agentOf = (t: string) => ({ "t-codex": "codex", "t-claude": "claude" })[t];
const name = (id: string) => ({ codex: "Codex", claude: "Claude Code" })[id] ?? id;
const ready = [{ id: "t-ready", title: "Monthly limits in the meter", at: now - 12 * 60_000, agentId: "claude", project: "lumen" }];

describe("111: what needs her, most urgent first", () => {
  const L = lists(board, ready, null, agentOf, name);
  it("an agent's failing checks, a found secret, a high advisory, a review asked of her, her own with changes asked, a thread ready to look at, an issue given to her", () => {
    expect(L.needs.map((r) => r.key)).toEqual(["pr:sam/relay#48", "alert:sam/relay#secret#1", "alert:sam/site#dependabot#7", "pr:sam/relay#50", "pr:sam/relay#51", "ready:t-ready", "issue:sam/site#27"]);
  });
  it("each row's one small line: the status in colour, where, the agent's or the author's face", () => {
    const [first, secret, adv, asked] = L.needs;
    expect([first.status, first.tone, first.place, first.agentId]).toEqual(["2 checks failing", "red", "relay #48", "codex"]);
    expect([secret.status, secret.tone, secret.icon]).toEqual(["Secret found", "red", "key-round"]);
    expect([adv.status, adv.tone, adv.title]).toEqual(["High · fixed in 7.0.6", "amber", "vite: path traversal in the dev server"]);
    expect([asked.status, asked.tone, asked.login]).toEqual(["Wants your review", "blue", "ann"]);
    expect(L.needs.find((r) => r.kind === "ready")?.status).toBe("Ready to look at");
  });
  it("the rest folds under N more: ready to merge, waiting on checks, a draft, an issue an agent is on, a low alert with no fix", () => {
    const by = Object.fromEntries(L.quiet.map((r) => [r.key, r.status]));
    expect(by).toEqual({
      "pr:sam/relay#52": "Ready to merge",
      "pr:sam/relay#53": "Waiting on checks",
      "pr:sam/relay#54": "Draft",
      "issue:sam/site#22": "Claude Code on it",
      "alert:sam/relay#dependabot#3": "Low · no fix yet",
    });
  });
  it("the tabs: every open pull request, the issues given to her, the alerts worst first", () => {
    expect(L.prs.length).toBe(6);
    expect(L.issues.map((r) => r.number)).toEqual([27, 22]);
    expect(L.security.map((r) => r.alert!.level)).toEqual(["high", "none", "low"]);
  });
  it("a repository chosen in the sidebar shows only its rows (a ready thread under its project's repository)", () => {
    const site = lists(board, ready, "sam/site", agentOf, name);
    expect(site.needs.map((r) => r.key)).toEqual(["alert:sam/site#dependabot#7", "issue:sam/site#27"]);
    const lumen = lists(board, ready, "sam/lumen", agentOf, name, (p) => (p === "lumen" ? "sam/lumen" : undefined));
    expect(lumen.needs.map((r) => r.key)).toEqual(["ready:t-ready"]);
  });
  it("a thread started from a row takes it off Needs you; it reads who is on it", () => {
    const b = { ...board, alerts: board.alerts.map((a) => (a.number === 7 ? { ...a, threadId: "t-claude" } : a)) };
    const L2 = lists(b, [], null, agentOf, name);
    expect(L2.needs.some((r) => r.key === "alert:sam/site#dependabot#7")).toBe(false);
    expect(L2.quiet.find((r) => r.key === "alert:sam/site#dependabot#7")?.status).toBe("Claude Code on it");
  });
  it("nothing read yet: only the threads ready to look at", () => {
    expect(lists(null, ready, null, agentOf, name).needs.map((r) => r.kind)).toEqual(["ready"]);
  });
  it("the words an agent gets, plain and whole", () => {
    expect(fixMessage(L.needs[0])).toBe("The checks on pull request #48 in sam/relay are failing: test / signer, lint. Find out why, fix it and push the fix to the pull request.");
    expect(fixMessage(L.needs[2])).toBe("Move vite to 7.0.6 in package.json. GitHub says: path traversal in the dev server (https://github.com/sam/site/security/dependabot/7). Run the tests after.");
    expect(fixMessage(L.needs.find((r) => r.kind === "issue")!)).toBe("Fix #27: Pricing toggle forgets yearly\nhttps://github.com/sam/site/issues/27");
    expect(placeOf("sam/certael-website", 27)).toBe("certael-website #27");
  });
});

describe("111: the MockEngine's board", () => {
  const eng = () => new MockEngine(world("demo"), { still: true, features: ROUND2 });
  it("reads as the protocol says, and a thread started from an issue ties to it", async () => {
    const m = eng();
    await m.call("hello", { token: "test", client: { name: "test", version: "0" } });
    const b = await m.call("review.board", {});
    expect(check(REVIEW_BOARD_METHODS["review.board"]!.reply, b, true)).toEqual([]);
    expect(b.repos.length).toBeGreaterThan(1);
    const issue = b.issues.find((i) => !i.threadId)!;
    const tid = [...(m as unknown as { threads: Map<string, unknown> }).threads.keys()][0];
    await m.call("review.link", { repo: issue.repo, kind: "issue", number: issue.number, threadId: tid });
    const again = await m.call("review.board", { fresh: true });
    expect(again.issues.find((i) => i.number === issue.number && i.repo === issue.repo)?.threadId).toBe(tid);
  });
});

describe("111: themes and the one icon pack", () => {
  const dir = path.join(__dirname, "../src/lib/screens/review");
  const files = fs.readdirSync(dir).filter((f) => fs.statSync(path.join(dir, f)).isFile()).map((f) => [f, fs.readFileSync(path.join(dir, f), "utf8")] as const);
  it("no colour of its own: every colour from the theme's tokens", () => {
    for (const [f, s] of files) {
      const code = s.replace(/\/\*[\s\S]*?\*\//g, "").replace(/<!--[\s\S]*?-->/g, "");
      expect(code.match(/#[0-9a-f]{3,8}\b|rgba?\(|hsla?\(/gi), f).toBeNull();
    }
  });
  it("no inline svg and no emoji", () => {
    for (const [f, s] of files) {
      expect(/<svg/i.test(s), f).toBe(false);
      expect(/\p{Extended_Pictographic}/u.test(s.replace(/[✓✗→]/g, "")), f).toBe(false);
    }
  });
});
