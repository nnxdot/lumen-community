<script lang="ts" module>
  // The terminal's look: a light terminal on the page's own ground, the text colour, and the palette's state colours
  // for ANSI (UI-RULES.md section 2). Each of the 16 is at least 4.69:1 on white; xterm.js lifts any other colour a
  // program asks for to 4.5:1 (minimumContrastRatio), so no text in it is under the rules' bar. Since round 14's Warm paper
  // the ground is the paper's (#f7f5f1) and each of the 16 is at least 4.69:1 on it.
  export const THEME = {
    background: '#f7f5f1',
    foreground: '#1c1c1b',
    cursor: '#1c1c1b',
    cursorAccent: '#f7f5f1',
    selectionBackground: '#e4e1db',
    selectionInactiveBackground: '#eae7e2',
    selectionForeground: '#1c1c1b',
    scrollbarSliderBackground: '#cfc8be',
    scrollbarSliderHoverBackground: '#a3a39e',
    scrollbarSliderActiveBackground: '#686863',
    black: '#1c1c1b',
    red: '#c4242a',
    green: '#247b50',
    yellow: '#a35c00',
    blue: '#2c67d1',
    magenta: '#6d52a8',
    cyan: '#0e7490',
    white: '#595956',
    brightBlack: '#686863',
    brightRed: '#ae542e',
    brightGreen: '#1e6b44',
    brightYellow: '#946410',
    brightBlue: '#3a5aa8',
    brightMagenta: '#be185d',
    brightCyan: '#5a6b86',
    brightWhite: '#1c1c1b',
  };
  // The dark theme's terminal (polish 26): on the dark card, the text the dark ink, the palette the dark theme's own
  // state and code colours (src/lib/styles/dark.css), each at least 4.6:1 on its ground (tools/dark.mjs checks them);
  // black and white swapped in weight, as a dark terminal has them.
  export const THEME_DARK = {
    background: '#1b1a18',
    foreground: '#ebe7e3',
    cursor: '#ebe7e3',
    cursorAccent: '#1b1a18',
    selectionBackground: '#45443f',
    selectionInactiveBackground: '#363532',
    selectionForeground: '#ebe7e3',
    scrollbarSliderBackground: '#454442',
    scrollbarSliderHoverBackground: '#72716f',
    scrollbarSliderActiveBackground: '#9a9995',
    black: '#9a9995',
    red: '#ea6e66',
    green: '#62a17c',
    yellow: '#c48853',
    blue: '#6799f0',
    magenta: '#a68ce8',
    cyan: '#4fa6c3',
    white: '#b8b7b2',
    brightBlack: '#9a9995',
    brightRed: '#e98a6a',
    brightGreen: '#5fa87d',
    brightYellow: '#d0a159',
    brightBlue: '#8ab1f7',
    brightMagenta: '#ec7697',
    brightCyan: '#8099c1',
    brightWhite: '#ebe7e3',
  };
</script>

<script lang="ts">
  // xterm.js (6.x, its DOM renderer) with its fit add-on, drawing the terminal the state attaches. Loaded the first
  // time a terminal is opened. Nothing in it runs while the terminal is quiet: no blinking cursor, no timer; it redraws
  // only when output comes or its size changes.
  import { onMount } from 'svelte';
  import { Terminal } from '@xterm/xterm';
  import { FitAddon } from '@xterm/addon-fit';
  import type { Terms } from './terms.svelte';
  import { term as pane } from './pane.svelte';
  import type { Os } from '../platform';
  import { palette } from '../theme/palette.svelte';
  import { look } from '../look.svelte';
  import { material } from '../window/material.svelte';
  import { looks } from '../theme/looks.svelte';
  import { BASE, effective } from '../theme/base';
  import { parseColour, type Rgba } from '../theme/colour';

  let {
    terms,
    os,
    fontSize = 12,
    lineHeight = 1.25,
    onCopy,
    onCtrl,
  }: { terms: Terms; os: Os; fontSize?: number; lineHeight?: number; onCopy?: (text: string) => void; onCtrl?: (held: boolean) => void } = $props();

  // xterm paints its own scrollable surface. Preserve the palette RGB for
  // contrast and inverse video while letting the window tint supply the ground.
  function hex([r,g,b]: Rgba) {
    return '#' + [r,g,b].map(v => Math.round(v).toString(16).padStart(2, '0')).join('');
  }
  const terminalTheme = $derived.by(() => {
    const mode = look.dark ? 'dark' : 'light';
    const theme = { ...(look.dark ? THEME_DARK : THEME) };
    const { id, modes } = looks.shown.theme;
    if (id !== BASE.id) {
      const bg = effective(modes[mode], BASE.modes[mode], 'ground-detail');
      const fg = effective(modes[mode], BASE.modes[mode], 'tx');
      if (bg) theme.background = theme.cursorAccent = hex(bg);
      if (fg) theme.foreground = theme.cursor = hex(fg);
    }
    // An explicitly imported editor palette overrides the app theme.
    Object.assign(theme, palette.current?.terminal);
    if (material.on && !material.sidebarOnly) {
      const bg = parseColour(theme.background);
      const opacity = 1 - material.strength / 100 * (material.glass ? .65 : .9);
      if (bg) theme.background = hex(bg) + Math.round(255 * bg[3] * opacity).toString(16).padStart(2, '0');
    }
    return theme;
  });

  let el: HTMLDivElement | undefined = $state();
  let t: Terminal | null = null;
  let fit: FitAddon | null = null;
  /** The phone's Ctrl key: held for the next key typed. */
  let ctrl = $state(false);

  export function focus() {
    t?.focus();
  }
  export function selection() {
    return t?.getSelection() ?? '';
  }
  export function paste(text: string) {
    t?.paste(text);
    t?.focus();
  }
  export function clear() {
    t?.clear();
  }
  export function holdCtrl(on = !ctrl) {
    ctrl = on;
    onCtrl?.(ctrl);
    return ctrl;
  }
  /** A key from the phone's row: Esc, Tab or an arrow, as the terminal's mode wants it. */
  export function key(k: 'esc' | 'tab' | 'up' | 'down' | 'left' | 'right') {
    if (!t) return;
    const app = t.modes.applicationCursorKeysMode;
    const arrow = { up: 'A', down: 'B', right: 'C', left: 'D' } as const;
    const seq = k === 'esc' ? '\x1b' : k === 'tab' ? '\t' : (app ? '\x1bO' : '\x1b[') + arrow[k];
    if (ctrl) holdCtrl(false);
    terms.write(seq);
  }

  /** Ctrl and a letter as the control character it stands for (Ctrl C is 0x03). */
  function withCtrl(d: string) {
    if (d.length !== 1) return d;
    const c = d.toUpperCase().charCodeAt(0);
    if (c >= 0x40 && c <= 0x5f) return String.fromCharCode(c & 0x1f);
    if (d === ' ') return '\x00';
    if (d === '?') return '\x7f';
    return d;
  }

  onMount(() => {
    let gone = false;
    let ro: ResizeObserver | null = null;
    let frame = 0;
    let sizeTimer: ReturnType<typeof setTimeout> | undefined;
    const start = async () => {
      // The font must be there before xterm.js measures a cell.
      try {
        await document.fonts.load(`${fontSize}px "JetBrains Mono"`);
      } catch {
        /* drawn with the fallback */
      }
      if (gone || !el) return;
      t = new Terminal({
        fontFamily: "'JetBrains Mono', ui-monospace, monospace",
        fontSize,
        lineHeight,
        fontWeight: 400,
        fontWeightBold: 600,
        letterSpacing: 0,
        allowTransparency: true,
        theme: terminalTheme,
        minimumContrastRatio: 4.5,
        cursorBlink: false,
        cursorStyle: 'block',
        cursorInactiveStyle: 'outline',
        scrollback: 2000,
        smoothScrollDuration: 0,
        macOptionIsMeta: false,
        allowProposedApi: false,
        drawBoldTextInBrightColors: false,
      });
      fit = new FitAddon();
      t.loadAddon(fit);
      // The app's keys and the system's stay theirs: Ctrl ` shows and hides the terminal, and on a Mac every ⌘ key
      // (copy, paste, the command menu). On Windows and Linux, Ctrl C copies when text is selected and Ctrl V pastes,
      // as Windows Terminal does; Ctrl Shift C and V too.
      t.attachCustomKeyEventHandler((e) => {
        if (e.type !== 'keydown') return true;
        if (e.ctrlKey && !e.metaKey && !e.altKey && e.code === 'Backquote') return false;
        if (os === 'mac' && e.metaKey) return false;
        if (os !== 'mac' && e.ctrlKey && !e.altKey && !e.metaKey) {
          const k = e.key.toLowerCase();
          if (k === 'c' && (e.shiftKey || t?.hasSelection())) {
            const s = t?.getSelection() ?? '';
            if (s) onCopy?.(s);
            t?.clearSelection();
            e.preventDefault();
            return false;
          }
          if (k === 'v') return false;
        }
        return true;
      });
      t.onData((d) => {
        if (ctrl) {
          holdCtrl(false);
          d = withCtrl(d);
        }
        terms.write(d);
      });
      t.onResize(({ cols, rows }) => {
        clearTimeout(sizeTimer);
        sizeTimer = setTimeout(() => void terms.resize(cols, rows), 80);
      });
      t.open(el);
      fit.fit();
      terms.setScreen({
        reset: () => t?.reset(),
        write: (data, drawn) => t?.write(data, drawn),
      });
      void terms.load(t.cols, t.rows);
      // Its size follows its box: only when the box changes, at most once a frame.
      ro = new ResizeObserver(() => {
        cancelAnimationFrame(frame);
        frame = requestAnimationFrame(() => {
          if (el && el.clientWidth > 0 && el.clientHeight > 0) fit?.fit();
        });
      });
      ro.observe(el);
      if (Date.now() - pane.focus < 3000) t.focus();
    };
    void start();
    return () => {
      gone = true;
      ro?.disconnect();
      cancelAnimationFrame(frame);
      clearTimeout(sizeTimer);
      terms.setScreen(null);
      t?.dispose();
      t = null;
    };
  });

  // The theme changed while the terminal is open: its colours follow at once.
  $effect(() => {
    const theme = terminalTheme;
    if (t) t.options.theme = theme;
  });

  // Asked to take the focus (More's Terminal, Ctrl `).
  $effect(() => {
    if (pane.focus && Date.now() - pane.focus < 3000) t?.focus();
  });
</script>

<div class="xt" class:ctrl bind:this={el}></div>
