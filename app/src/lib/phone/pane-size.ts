// Keep a compact phone's worth of space on both sides, including after rotation.
export const seamWidth = 20;
export const paneMin = 320;
export function paneSize(width: number, fraction: number) {
  const room = width - seamWidth;
  if (room <= paneMin * 2 || !Number.isFinite(room)) return null;
  const min = Math.max(paneMin, Math.ceil(room / 3));
  const max = room - min;
  const left = Math.min(max, Math.max(min, Math.round(room * (Number.isFinite(fraction) ? fraction : .5))));
  return { left, min, max, room };
}
