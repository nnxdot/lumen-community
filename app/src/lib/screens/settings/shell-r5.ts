// What Settings' cards ask of the app's shell (round 5, lane p6), loaded with Settings rather than in the first
// script's shell.ts. Each is false or null in a browser and on a phone.
import { invoke } from '@tauri-apps/api/core';
import { inTauri } from '../../engine/in-tauri';

/** About's Logs: the engine's log itself, opened by the system's own app for it; the folder while there is none. */
export async function openLog(): Promise<boolean> {
  if (!inTauri()) return false;
  return invoke<boolean>('shell_open_logs', { file: true });
}
/** Projects' "Open its folder": the shell opens only a folder that is there. */
export async function openFolder(path: string): Promise<boolean> {
  if (!inTauri()) return false;
  return invoke<boolean>('shell_open_folder', { path });
}
/** This app's own process, for About's live line (the engine reads its cost by `engine.cost`). */
export async function shellPid(): Promise<number | null> {
  if (!inTauri()) return null;
  return invoke<number>('shell_pid').catch(() => null);
}
