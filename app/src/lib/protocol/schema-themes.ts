// THEMES.md: the runtime checks of the themes' methods, events and objects. Not in the first script: they load with the
// tests that merge them over schema.ts's METHODS, EVENTS and OBJECTS.
import type * as P from './types';
import type * as T from './types-themes';
import { arr, bool, dict, int, lit, num, obj, opt, str, type Check } from './schema';

const by = lit('lumen', 'agent', 'person');
export const Theme = obj({
  format: str,
  id: str,
  name: str,
  by,
  modes: obj({ light: dict(str), dark: dict(str) }),
  fonts: obj({ body: str, mono: str, title: str, titleCase: lit('none', 'upper') }),
  shape: obj({ radius: num }),
  density: lit('compact', 'normal', 'roomy'),
  rules: lit('none', 'hairline'),
  icons: lit('solar', 'pixel', 'set'),
  material: lit('none', 'oil'),
  motion: lit('normal', 'dissolve'),
  fillMotion: opt(lit('none', 'sheen', 'drift', 'grain', 'sparkle', 'pixels')),
  background: opt(obj({ scene: lit('none', 'dunes', 'glow', 'tide'), strength: lit('quiet', 'clear'), ink: str })),
  css: opt(str),
  iconSet: opt(obj({ set: str, map: opt(dict(str)) })),
  work: opt(obj({ line: opt(obj({ colour: opt(str), thickness: opt(num), speed: opt(lit('still', 'slow', 'normal', 'fast')), shape: opt(lit('round', 'square')) })), glow: opt(obj({ colour: opt(str), thickness: opt(num), speed: opt(lit('still', 'slow', 'normal', 'fast')), shape: opt(lit('comet', 'ring')) })) })),
});
export const ThemeKept = obj({ theme: Theme, version: int, savedAt: num, savedBy: by, note: opt(str), builtin: opt(bool) });
const ThemeVersion = obj({ version: int, savedAt: num, savedBy: by, note: opt(str) });
const empty = obj({});
const one = obj({ theme: ThemeKept });

export const THEME_METHODS: Partial<Record<P.Method, { params: Check<unknown>; reply: Check<unknown> }>> = {
  'theme.list': { params: empty, reply: obj({ themes: arr(ThemeKept), defaultTheme: str }) },
  'theme.get': { params: obj({ id: str, version: opt(int) }), reply: obj({ theme: ThemeKept, history: arr(ThemeVersion) }) },
  'theme.save': { params: obj({ theme: Theme, note: opt(str) }), reply: one },
  'theme.delete': { params: obj({ id: str }), reply: empty },
  'theme.restore': { params: obj({ id: str, version: int }), reply: one },
  'theme.use': { params: obj({ id: str }), reply: obj({ defaultTheme: str }) },
  'theme.report': { params: obj({ id: str, version: int, problems: arr(str) }), reply: empty },
  'theme.icons': { params: obj({ iconSet: obj({ set: str, map: opt(dict(str)) }) }), reply: obj({ set: str, credit: str, icons: dict(obj({ body: str, width: int, height: int })) }) },
  'theme.font': { params: obj({ family: str, preview: opt(bool) }), reply: obj({ family: str, faces: arr(obj({ weight: str, style: str, unicodeRange: opt(str), data: str })) }) },
};
export const THEME_EVENTS: Partial<Record<P.EventName, Check<unknown>>> = { theme: one, 'theme.gone': obj({ id: str }) };
export const THEME_OBJECTS = { Theme, ThemeKept } as const;

type Of<C> = C extends { __t?: [infer X] } ? X : never;
type Same<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
const sameShapes: { kept: Same<Of<typeof ThemeKept>, T.ThemeKept> } = { kept: true };
void sameShapes;
