import type { Step } from '../../protocol/types';

// Only show image reads from the computer's existing thread.file reader.
// Avoid links, data URLs, network shares and free-form tool output.
export function imageRead(s: Step) {
  const path = s.path?.trim();
  return s.kind === 'read' && (s.state === 'running' || s.state === 'ok') && !!path &&
    /\.(png|jpe?g|gif|webp|svg)$/i.test(path) && !/^(?:[/\\]{2}|[a-z][a-z0-9+.-]+:)/i.test(path);
}

export const previewMs = 5000;

// Paths only, newest last. The viewer reads exactly one picture on demand.
export function recentPictures(steps: readonly Step[]) {
  const paths: string[] = [];
  for (let i = steps.length - 1; i >= 0 && paths.length < 3; i--) {
    const step = steps[i];
    if (imageRead(step) && !paths.includes(step.path!)) paths.push(step.path!);
  }
  return paths.reverse();
}
