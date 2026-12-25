// The thread's tools on its bar on a computer (round 11, lane r11-bar): Terminal, Files, Preview and Side by Side, each
// a toggle lit while its pane shows, each only where the engine has it. The same list is what More holds when the bar
// is too narrow for the keys (`toolFold`). Loaded with the thread's pane, not in the first script.
import type { App } from '../../state/app.svelte';
import { openTerminal, paneOpen, showPane } from '../../terminal/pane.svelte';
import { filesShown, openFiles, showFiles, WF0 } from '../files/open.svelte';
import { previewShown, showPreview } from '../../preview/pane.svelte';
import { openPreview, WVP } from '../../preview/open.svelte';
import { split } from '../side/split-ids.svelte';
import { toSplit } from '../side/side.svelte';
import { WSD } from '../side/words-side';
import { WT } from '../../words-terminal';
import { WB } from './words-bar';
import { addonTools } from '../../addons/screens/panes.svelte';
import { WH26 } from '../../words-r26-head';
import { usedTool } from './recent-tools';
import { sideSwitch } from './pane-motion.svelte';

export interface Tool {
  id: 'terminal' | 'files' | 'preview' | 'side' | `addon:${string}`;
  icon: string;
  on: boolean;
  label: string;
  /** Round 26 (item 36): the pane's name, which its key shows while the pane is open ("Preview"). An add-on's pane
   *  has none here, and its key stays an icon. */
  name?: string;
  /** Round 26 (item 36): what the pane has to say, on its key: the Files key's number of files the thread changed. */
  count?: number;
  /** The tooltip, with its key after "|" where it has one. */
  tip: string;
  act: () => void;
}

/** Threads whose bar has folded its tool keys into More. */
export const toolFold = $state<Record<string, boolean>>({});
/** Round 26 (item 36): threads whose bar has dropped the open pane's name from its key (the name goes first). */
export const toolBare = $state<Record<string, boolean>>({});

export function toolsOf(app: App, id: string, column: boolean): Tool[] {
  const s = app.shells.get(id);
  if (app.layout !== 'computer' || !s) return [];
  const out: Tool[] = [];
  if (app.has('terminal')) {
    const on = paneOpen(id);
    const label = on ? WT.hide : WT.openTerminal;
    out.push({ id: 'terminal', icon: 'terminal', on, label, name: WH26.terminal, tip: `${label}|${WT.key(app.os)}`, act: () => (on ? showPane(id, false) : openTerminal(app, id)) });
  }
  const pv = app.has('preview') && previewShown(id);
  if (app.has('files-panel')) {
    // One of Files and Preview shows at a time; Preview wins (as the panes do).
    const on = filesShown(id) && !pv;
    const label = on ? WB.hideFiles : WF0.showFiles;
    const count = s.change?.files || undefined;
    out.push({ id: 'files', icon: 'folder', on, label, name: WH26.files, count, tip: count ? `${label}. ${WH26.changed(count)}.` : label, act: () => (on ? showFiles(id, false) : openFiles(app, id)) });
  }
  // Round 28 (item 108): a column of Side by Side shows its preview too, over the column or beside its thread when the
  // column is wide enough (side.css); its tab's menu has the item.
  if (app.has('preview')) {
    const label = pv ? WB.hidePreview : WVP.openPreview;
    out.push({ id: 'preview', icon: 'globe', on: pv, label, name: WH26.preview, tip: label, act: () => (pv ? showPreview(id, false) : openPreview(app, id)) });
  }
  if (!s.sideOf) {
    const on = column && split.ids.includes(id);
    const label = on ? WB.takeOut : split.ids.length ? WSD.addToSide : WSD.sideBySide;
    out.push({ id: 'side', icon: 'columns-2', on, label, name: WH26.side, tip: label, act: () => void sideSwitch(!on, () => (on ? (split.ids = split.ids.filter((x) => x !== id)) : toSplit(app, id)), () => on || !!document.querySelector('.sbs')) });
  }
  out.push(...addonTools(app, id));
  return out.map(t => ({
    ...t,
    act: () => {
      if (!t.on && t.id !== 'side') usedTool(t.id);
      t.act();
    },
  }));
}
