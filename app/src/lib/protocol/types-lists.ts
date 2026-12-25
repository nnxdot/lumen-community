// Round 27 (lane lists, Sam's 96): her own order of the threads in the Inbox and in Threads, kept with the settings
// (`Settings.listOrders`, lumen-proto `list_order.rs`), so it survives a restart and every device connected to the
// computer has the same order, as it has the rest of her settings. Each place is one list of thread ids in her order;
// a thread not in it (a new one) shows first. `settings.set` with `listOrders` replaces the whole of it: `{}` (or a
// place left out) is the usual order. An engine that keeps it says `list-order` in its features; with one that doesn't,
// the order is kept on the device.
import type { Id } from './types';

export interface ListOrders {
  inbox?: Id[];
  threads?: Id[];
}
