import { expect, it } from 'vitest';
import { BASE } from '../src/lib/theme/base';
import { checkTheme } from '../src/lib/theme/format';
import { liveAccent } from '../src/lib/updates/live-accent';
import { liveCss } from '../src/lib/updates/live';
import { appVariables } from '../src/lib/tools/app-theme';
import { context, handshake } from '../src/lib/tools/app-rpc';

it('keeps live buttons, hover, text and selected rows readable for both modes', () => {
  for (const hex of ['000000','ffffff','00ff00','0000ff','ffff00','ff0000','ff00ff','00ffff','777777','808080','306bea','b8501f','ABCDEF']) {
    const theme = structuredClone(BASE);
    for (const mode of ['light','dark'] as const) {
      const css = liveAccent('#' + hex, mode);
      const tokens = Object.fromEntries(css.split(';').map(decl => decl.replace(/^--color-/, '').split(':')));
      expect(Object.keys(tokens), mode + hex).toHaveLength(6);
      Object.assign(theme.modes[mode], tokens);
    }
    expect(checkTheme(theme), hex).toEqual([]);
  }
  expect(liveCss({accentLight:'#ff0000'})).toContain(':not([data-accent-chosen])');
  expect(liveAccent('url(https://example.invalid)', 'light')).toBe('');
});

it('shares only resolved presentation variables with embedded apps and reports the host platform', () => {
  const vars = appVariables(key => ({
    '--color-tx':' #212121 ', '--color-g':'#fff', '--radius-8':'8px', '--font-body':'Lora, serif',
    '--color-acc':'var(--bad)', '--color-ask':'red;}body{}', '--color-line':'url(external)',
    '--font-mono':'</style><script>', '--secret':'no',
  } as Record<string,string>)[key] ?? '');
  expect(vars).toEqual({'--color-text-primary':'#212121','--color-ring-secondary':'#212121',
    '--color-background-primary':'#fff','--border-radius-md':'8px','--font-sans':'Lora, serif'});
  expect(handshake(true,true,vars).hostContext).toEqual(context(true,true,vars));
  expect(context(false).platform).toBe('desktop');
  expect(context(true,true,vars)).toMatchObject({platform:'mobile',theme:'dark',styles:{variables:vars}});
});

import { widgetPalette } from '../src/lib/theme/widget';

it('sends only four opaque widget colors with sufficient contrast, or uses native defaults', () => {
  const palette = (ground: string, accent: string) => widgetPalette(k=>({
    '--color-g':ground,'--color-tx':'#000','--color-m1':'rgba(0,0,0,.8)','--color-acc-tx':accent,
  } as Record<string,string>)[k] ?? '');
  expect(palette('#fff','#2753ab')).toEqual([0xffffff,0,0x333333,0x2753ab]);
  expect(palette('transparent','#2753ab')).toBeNull();
  expect(palette('#fff','#ffffaa')).toBeNull();
  expect(palette('#fff','url(external)')).toBeNull();
  for (const mode of ['light','dark'] as const) {
    expect(widgetPalette(key=>BASE.modes[mode][key.slice(8)])).toHaveLength(4);
  }
});
