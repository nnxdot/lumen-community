// Round 15 (lane desk, item 9, docs/reports/R15-DESK.md): the app is one page. Whatever address inside the app a
// window loads (`/`, `/index.html?window=thread&id=…` as a window of its own used to, a path no page has), the router
// draws that one page and never its 404; the query and the hash stay as they are for the page to read.
import type { Reroute } from '@sveltejs/kit/hooks';

export const reroute: Reroute = () => '/';
