// Round 29 (lane review, Sam's 133; docs/reports/R29-REVIEW.md): the Review page's lists scroll to their last row, the
// kept board comes at once with `reading`, the `review.board` event brings the new one, and only the rows that changed
// come in. (The engine's own side: crates/lumen-engine/tests/review_board_r29.rs.)
import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import { changedRows } from "../src/lib/screens/review/board.svelte";
import type { ReviewBoard } from "../src/lib/protocol/types-review";
import { check } from "../src/lib/protocol/schema";
import { REVIEW_BOARD_EVENTS, REVIEW_BOARD_METHODS } from "../src/lib/protocol/schema-review";
import { MockEngine, ROUND2 } from "../src/lib/engine/mock/MockEngine";
import { world } from "../src/lib/engine/mock/sets";
import type { EventFrame } from "../src/lib/protocol/types";

const now = 1_800_000_000_000;
const pr = (n: number, o: Record<string, unknown> = {}) => ({ repo: "sam/relay", why: "other", number: n, title: `PR ${n}`, state: "open", author: "ann", head: "b", base: "main", at: now - n, url: `https://github.com/sam/relay/pull/${n}`, checks: "passing", review: "required", comments: 0, add: 1, del: 0, ...o });
const board = (prs: unknown[]): ReviewBoard => ({ at: now, repos: [{ repo: "sam/relay", health: "passing" }], prs, issues: [], alerts: [] }) as unknown as ReviewBoard;

describe("133: the rows that changed", () => {
  it("are the new ones and those whose words changed, never a first board's", () => {
    const was = board([pr(1), pr(2), pr(3)]);
    expect(changedRows(null, was)).toEqual([]);
    expect(changedRows(was, board([pr(1), pr(2, { comments: 1 }), pr(3), pr(4)]))).toEqual(["pr:sam/relay#2", "pr:sam/relay#4"]);
    expect(changedRows(was, board([pr(3), pr(1)]))).toEqual([]);
  });
});

describe("133: the MockEngine keeps the board as the engine does", () => {
  it("gives the kept board at once, reads again behind it, and sends the new one", async () => {
    const m = new MockEngine(world("demo"), { still: true, features: ROUND2 });
    await m.call("hello", { token: "test", client: { name: "test", version: "0" } });
    await m.call("sync", {});
    const got: EventFrame[] = [];
    m.listen((f) => void got.push(f as EventFrame));
    const first = await m.call("review.board", {});
    expect(first.reading).toBeFalsy();
    const kept = await m.call("review.board", { fresh: true });
    expect(check(REVIEW_BOARD_METHODS["review.board"]!.reply, kept, true)).toEqual([]);
    expect([kept.reading, kept.at]).toEqual([true, first.at]);
    await new Promise((r) => setTimeout(r, 1700));
    const ev = got.find((f) => f.event === "review.board") as { data: { board?: ReviewBoard } } | undefined;
    expect(ev?.data.board).toBeTruthy();
    expect(check(REVIEW_BOARD_EVENTS["review.board"]!, ev!.data, true)).toEqual([]);
    expect(ev!.data.board!.at).toBeGreaterThan(first.at);
    expect(changedRows(first, ev!.data.board!)).toHaveLength(1);
    const after = await m.call("review.board", {});
    expect([after.reading ?? false, after.at]).toEqual([false, ev!.data.board!.at]);
  });
});

describe("133: every list scrolls to its last row", () => {
  it("nothing in Review's scroller shrinks below its rows", () => {
    const css = fs.readFileSync(path.join(__dirname, "../src/lib/screens/review/review.css"), "utf8");
    expect(css).toMatch(/\.rvscroll > \*\s*\{\s*flex-shrink: 0;/);
  });
});
