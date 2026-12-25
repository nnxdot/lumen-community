// A textarea does the editing. Both overlays must shape and wrap its text the
// same way. The CSS font shorthand can be empty (e.g. tabular figures), and
// reapplying a computed pixel line height can round differently on every line.
const metrics = [
  'font-family', 'font-size', 'font-weight', 'font-stretch', 'font-style',
  'font-variant', 'font-kerning', 'font-feature-settings', 'font-variation-settings',
  'font-optical-sizing', 'font-size-adjust', 'font-synthesis', 'text-rendering',
  'text-transform', 'letter-spacing', 'word-spacing', 'text-indent', 'text-align',
  'tab-size', 'padding', 'overflow-wrap', 'word-break', 'direction',
];

export function mirrorField(field: HTMLTextAreaElement, view: HTMLElement) {
  const style = getComputedStyle(field);
  const width = field.clientWidth, height = field.clientHeight;
  const gutter = field.offsetWidth - width;
  const leading = field.computedStyleMap?.().get('line-height')?.toString();
  for (const key of metrics) view.style.setProperty(key, style.getPropertyValue(key));
  // WebViews without Typed OM still need the composer's unitless line height.
  const normal = Math.abs(parseFloat(style.lineHeight) - parseFloat(style.fontSize) * 1.45) < 0.001;
  view.style.lineHeight = leading || (normal ? '1.45' : style.lineHeight);
  // Preserve subpixel widths; clientWidth rounds to the nearest whole pixel.
  view.style.width = (parseFloat(style.width) - gutter || width) + 'px';
  view.style.height = height + 'px';
  return style.color;
}
