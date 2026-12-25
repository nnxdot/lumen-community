// Round 23 (lane inbox, Sam's 12, "Pinned threads on top"): in the Inbox, pinned threads sit in a small Pinned group
// above the rest, whatever their age; each keeps its own state on its row. One rule for the computer's list, the
// phone's and the Fold's, and for the order J and K walk (app.listOrder).
export function pinFirst(
  ids: string[],
  pinned: (id: string) => boolean,
): string[] {
  const a: string[] = [];
  const b: string[] = [];
  for (const id of ids) (pinned(id) ? a : b).push(id);
  return a.length ? [...a, ...b] : ids;
}

export type InboxItem =
  | { t: "row"; id: string }
  | { t: "gh"; id: string; label: string; pin?: boolean }
  | { t: "clear"; id: string };

/** The Inbox's rows for a tab: the Pinned group first (from Needs you and Changed alike), then what needs her, then
 *  the Changed group, as before. */
export function inboxItems(
  tab: "need" | "changed",
  need: string[],
  changed: string[],
  needCount: number,
  pinned: (id: string) => boolean,
  words: { pinned: string; changed: string },
): InboxItem[] {
  const pin = (ids: string[]) => ids.filter(pinned);
  const rest = (ids: string[]) => ids.filter((id) => !pinned(id));
  const out: InboxItem[] = [];
  const head = (ids: string[]) => {
    if (!ids.length) return;
    out.push({ t: "gh", id: "gh-pinned", label: words.pinned, pin: true });
    for (const id of ids) out.push({ t: "row", id });
  };
  if (tab === "changed") {
    head(pin(changed));
    for (const id of rest(changed)) out.push({ t: "row", id });
    return out;
  }
  const ch = rest(changed);
  if (!needCount && changed.length) out.push({ t: "clear", id: "clear" });
  head([...pin(need), ...pin(changed)]);
  for (const id of rest(need)) out.push({ t: "row", id });
  if (ch.length) {
    out.push({ t: "gh", id: "gh-changed", label: words.changed });
    for (const id of ch) out.push({ t: "row", id });
  }
  return out;
}
