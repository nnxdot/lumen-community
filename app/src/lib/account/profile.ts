export const banners = ['tide', 'dusk', 'sunrise', 'forest'] as const;
export type Identity = {
  name: string; handle: string; avatar: string; banner: typeof banners[number]; bannerImage?: string;
  bio: string; status: string; expires: number;
};
export type Sharing = { top?: boolean; total: boolean; daily: boolean; agents: boolean };
export type Activity = {
  top?: string[]; day: number; days: number[]; total: number; agents: { name: string; tokens: number }[];
};
export type Command =
  | { op: 'get' }
  | { op: 'save'; identity: Identity; revision?: string }
  | ({ op: 'publish'; revision: string; named?: boolean; live?: boolean } & Sharing)
  | { op: 'unpublish' | 'delete'; revision: string };
export type Snapshot = {
  named?: boolean; live?: boolean; liveHere?: boolean; liveOutside?: boolean; updated?: number;
  outsideEnabled?: boolean; pro: boolean; revision?: string; identity?: Identity; link?: string; sharing?: Sharing; activity?: Activity;
};

export const privateStats = (): Sharing => ({ total: false, daily: false, agents: false });
export const blank = (): Identity => ({ name: '', handle: '', avatar: '', banner: 'tide', bio: '', status: '', expires: 0 });

export function sharing(choice: Sharing): Sharing {
  if (!choice.total) return privateStats();
  const { total, daily, agents, top } = choice;
  return { total, daily, agents, ...(daily && agents && top ? { top: true } : {}) };
}

function dayLabel(day: number) {
  return new Date(day * 86_400_000).toLocaleDateString(undefined, { dateStyle: 'medium', timeZone: 'UTC' });
}

export function activityRange(activity: Activity) {
  if (!activity.days.length) return '';
  return `${dayLabel(activity.day - activity.days.length + 1)} – ${dayLabel(activity.day)} UTC`;
}

export function summary(activity: Activity, weeks: number) {
  const days = activity.days.slice(-7 * weeks);
  let streak = 0;
  while ((days.at(-streak - 1) ?? 0) > 0) streak++;
  const peak = Math.max(...days, 1);
  const cells = days.map((tokens, i) => {
    const day = activity.day - days.length + i + 1;
    const date = new Date(day * 86_400_000);
    const label = dayLabel(day);
    const month = i % 7 === 0 && date.getUTCDate() <= 7
      ? date.toLocaleDateString(undefined, { month: 'short', timeZone: 'UTC' }) : '';
    const top = activity.top?.[activity.days.length - days.length + i];
    return { tokens, label, month, top, tone: Math.ceil(5 * Math.sqrt(tokens / peak)) };
  });
  return { cells, total: days.reduce((sum, n) => sum + n, 0), active: days.filter(Boolean).length, streak };
}

export function avatarUrl(encoded: string) {
  return 'data:image/jpeg;base64,' + encoded.replaceAll('-', '+').replaceAll('_', '/');
}

// Crop locally and re-encode a thumbnail. No original file, filename, location
// metadata, SVG markup or external image URL reaches the profile.
export async function thumbnail(file: File): Promise<string> {
  return (await crop(file, 160, 160, 32768, 50)).encoded;
}

export function bannerCrop(file: File, position: number) {
  return crop(file, 1200, 336, 131072, position);
}

async function crop(file: File, width: number, height: number, limit: number, position: number) {
  if (!['image/png', 'image/jpeg', 'image/webp'].includes(file.type) || file.size > 8 * 1024 * 1024) {
    throw new Error('Choose a JPEG, PNG or WebP up to 8 MB.');
  }
  const bitmap = await createImageBitmap(file);
  try {
    const scale = Math.min(bitmap.width / width, bitmap.height / height);
    const cropWidth = width * scale, cropHeight = height * scale;
    const offset = position / 100;
    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const pen = canvas.getContext('2d');
    if (pen && scale) {
      pen.drawImage(bitmap, (bitmap.width - cropWidth) * offset, (bitmap.height - cropHeight) * offset,
        cropWidth, cropHeight, 0, 0, width, height);
      for (const quality of [0.9, 0.75, 0.5, 0.32, 0.18]) {
        const data = canvas.toDataURL('image/jpeg', quality).split(',')[1];
        if (data && data.length <= limit) {
          const encoded = data.replaceAll('+', '-').replaceAll('/', '_').replace(/=+$/, '');
          const extra = bitmap.width * height - bitmap.height * width;
          const labels = extra > 0 ? ['Left', 'Center', 'Right'] : extra < 0 ? ['Top', 'Center', 'Bottom'] : [];
          return { encoded, labels };
        }
      }
    }
    throw new Error('Choose a smaller picture.');
  } finally {
    bitmap.close();
  }
}
