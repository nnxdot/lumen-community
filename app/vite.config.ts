import { sveltekit } from '@sveltejs/kit/vite';
import adapter from '@sveltejs/adapter-static';
import tailwindcss from '@tailwindcss/vite';
import { defineConfig } from 'vitest/config';
import { fileURLToPath } from 'node:url';
import { frozenPrototype } from './frozen-prototype.ts';

// LUMEN_SHELL=tauri (set by scripts/build.mjs and by the Tauri config's build commands): the app's own build.
// browser.ts, with the MockEngine and the WsEngine, is swapped for browser-none.ts so neither is in it.
const TAURI = process.env.LUMEN_SHELL === 'tauri';
const DEBUG = process.env.LUMEN_DEBUG === '1';
const browser = fileURLToPath(new URL('./src/lib/engine/browser.ts', import.meta.url));
const browserNone = fileURLToPath(new URL('./src/lib/engine/browser-none.ts', import.meta.url));
const noBrowserEngines = {
  name: 'lumen-no-browser-engines',
  enforce: 'pre' as const,
  async resolveId(this: { resolve: (s: string, i?: string, o?: object) => Promise<{ id: string } | null> }, source: string, importer?: string) {
    if (!TAURI || !source.endsWith('/browser') || !importer) return null;
    const r = await this.resolve(source, importer, { skipSelf: true });
    return r && r.id === browser ? browserNone : null;
  },
};

export default defineConfig({
  define: { __LUMEN_TAURI__: JSON.stringify(TAURI), __LUMEN_DEBUG__: JSON.stringify(DEBUG), __LUMEN_BUILT__: JSON.stringify(new Date().toISOString().slice(0, 10)) },
  plugins: [
    noBrowserEngines,
    frozenPrototype,
    tailwindcss(),
    sveltekit({
      // A single-page app: no server rendering, one index.html that boots the client (Tauri has no server).
      adapter: adapter({ pages: 'build', assets: 'build', fallback: 'index.html', strict: true }),
      output: { bundleStrategy: 'split' },
      // Round 15 (lane desk, item 9): the page's files by their address from the app's root (`/_app/…`), not from the
      // page's own: any address inside the app draws the one page (src/hooks.ts), and a deeper one (`/a/b`) would
      // have looked for its scripts under `/a/_app/…`, which falls back to index.html, not a script.
      paths: { relative: false },
    }),
  ],
  // Tauri's dev window loads the dev server; a port of the app's own, never 47300, 47610 or 47970.
  server: { host: '127.0.0.1' },
  clearScreen: false,
  preview: { host: '127.0.0.1' },
  build: {
    target: 'es2022',
    rolldownOptions: {
      output: {
        // What a computer's first page needs anyway stays together in one chunk: without this, every small module the
        // phone's lazy code shares with the first page (the words, faces, icons, the state) became a chunk of its
        // own, and the first load fetched 24 files instead of 13 and grew by their wrappers. A question's and a failure's
        // detail, a review's state, the cards' answers and the MockEngine's data sets other than the demo load when first
        // needed (round 9, lane fix: the joined tree's first script was over its cap), and the few modules only lazy code
        // imports (a phone's account, New thread's picks, the spend line, the access note, the kit's names, a path)
        // are left to it. Round 14: the icons the first screens don't show (ui/icons-more.ts) load when first drawn.
        // Round 16, lane join: the merged rounds 15 and 16 measured 175.9 KB. The group's names drag in what they import
        // (rolldown takes a group's dependencies with it), and a turn's steps (screens/Steps, After and StepsHead, and
        // with them round 16's MCP steps: tools/servers, mcp-step, icons-tools) and a dozen small parts had come to be
        // reached only from lazy code (a thread's messages, a phone's pages, Settings): they load with what draws them.
        codeSplitting: {
          groups: [
            {
              name: 'app',
              test: /\/src\/lib\/(words(?!-)|time|faces|platform|keys|shell(?!\/(tauri|browser|phone-account))|Host|ui\/(?!(SpentLine|AccessNote|kit-icon-names|Path|tips|StepsHead|ListPicture|AccessChip|Kbd|keycap|Mark|FoldSeam|DiffSquares|Says|ReachBars|CountPill|BotLabel|MenuPop)\b|icons-more\.ts)|state\/(?!lazy|work|link|settings|memory|cards-req|review|newpick|agent-missing|answer-gone)|protocol\/|engine\/(engine|frames|index|browser|in-tauri|mock\/(MockEngine|world|demo))|oil\/|screens\/(Sidebar|ListColumn|InboxRow|Detail|DetailHead|DetailFoot|RequestDetail|ZeroDetail|Who|Toast))\b/,
              priority: 10,
            },
            {
              // A project's memory (MEMORY.md): its words, rules, state and screens together, so each lazy part that
              // uses them names one chunk to preload, not five.
              name: 'memory',
              test: /\/src\/lib\/(memory-text|words-memory|state\/memory|screens\/memory\/)/,
              priority: 9,
            },
          ],
        },
      },
    },
  },
  // Keep per-file isolation while avoiding one Node process per test file.
  test: { pool: 'threads', include: ['tests/**/*.test.ts'], environment: 'node' },
});
