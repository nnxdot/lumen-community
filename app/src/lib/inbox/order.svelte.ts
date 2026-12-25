// Round 27 (lane lists, Sam's 96): where her own order is kept. With an engine that keeps it (feature `list-order`), in
// her settings there (`listOrders`), so it survives a restart and every device connected to that computer has it, as it
// has the rest of her settings; with one that doesn't, on this device only. A move shows at once and is taken back if
// the engine refuses it.
import type { App } from "../state/app.svelte";
import type { ListOrders } from "../protocol/types";
import { tidyOrders } from "./order";
import type { GPlace } from "./grouping";

const KEY = "lumen.listOrder";
function read(): ListOrders {
  try {
    const v = typeof localStorage !== "undefined" ? localStorage.getItem(KEY) : null;
    return (v && tidyOrders(JSON.parse(v))) || {};
  } catch {
    return {};
  }
}
const here = $state<{ o: ListOrders }>({ o: read() });

const kept = (app: App) => app.has("list-order") && !!app.settings;

/** Her order of a place, or undefined for the usual order. */
export function herOrder(app: App, place: GPlace): readonly string[] | undefined {
  const l = (kept(app) ? app.settings!.listOrders : here.o)?.[place];
  return l?.length ? l : undefined;
}

/** Her order of a place from now on; null takes it back to the usual order. */
export async function setHerOrder(app: App, place: GPlace, ids: string[] | null) {
  const was = (kept(app) ? app.settings!.listOrders : here.o) ?? {};
  const next: ListOrders = { ...was };
  if (ids?.length) next[place] = ids;
  else delete next[place];
  if (!kept(app)) {
    here.o = next;
    try {
      localStorage.setItem(KEY, JSON.stringify(next));
    } catch {
      /* a page with no storage keeps it for this visit only */
    }
    return true;
  }
  const before = app.settings!.listOrders;
  app.settings = { ...app.settings!, listOrders: next };
  try {
    const r = await app.engine.call("settings.set", { listOrders: next });
    app.settings = r.settings;
    return true;
  } catch (e) {
    if (app.settings) app.settings = { ...app.settings, listOrders: before };
    app.fail(e);
    return false;
  }
}
