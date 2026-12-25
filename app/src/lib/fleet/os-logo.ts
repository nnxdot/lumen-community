import type { Machine } from '../protocol/types';
// Simple Icons 16.41 (CC0), bundled locally so devices never make logo requests.
import icons from './os-icons.json';

export function logo(m: Machine) {
  if (m.os !== 'linux') return icons[m.os];
  const id = m.distro?.startsWith('opensuse-') ? 'opensuse' : m.distro;
  return id && id !== 'windows' && id !== 'mac' && Object.hasOwn(icons, id)
    ? icons[id as keyof typeof icons]
    : icons.linux;
}
