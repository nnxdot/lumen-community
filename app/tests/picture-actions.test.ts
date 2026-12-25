import { expect, test, vi } from 'vitest';
import { pictureActions } from '../src/lib/shell/pictures';

function bridge() {
  const port = { postMessage: vi.fn<(data: ArrayBuffer) => void>(), onmessage: null as ((e: MessageEvent<string>) => void) | null };
  const actions = pictureActions(port);
  return { ...actions, port, answer: (data: string) => port.onmessage!({ data } as MessageEvent<string>) };
}

test('Android copy waits for the native clipboard, preserves binary data and can retry', async () => {
  const { copyPng, saveBytes, port, answer } = bridge();
  const data = Uint8Array.of(137, 80, 78, 71, 0, 255);
  const copy = copyPng!(data);
  const packet = new Uint8Array(port.postMessage.mock.calls[0][0]);
  expect(JSON.parse(new TextDecoder().decode(packet.slice(0, packet.indexOf(10))))).toMatchObject({ action: 'copy', mime: 'image/png' });
  expect(packet.slice(packet.indexOf(10) + 1)).toEqual(data);
  await expect(saveBytes!('a', data, 'image/png')).rejects.toThrow();
  answer('error');
  await expect(copy).rejects.toThrow();
  const retry = copyPng!(data);
  answer('ok');
  await expect(retry).resolves.toBeUndefined();
});

test('Download sends the original name, type and bytes, distinguishes cancellation from failure', async () => {
  const { saveBytes, port, answer } = bridge();
  const name = '🌱\nimage.webp';
  const original = Uint8Array.of(10, 0, 10, 255);
  for (const status of ['cancel', 'ok']) {
    const result = saveBytes!(name, original, 'image/webp');
    const packet = new Uint8Array(port.postMessage.mock.lastCall![0]);
    expect(JSON.parse(new TextDecoder().decode(packet.slice(0, packet.indexOf(10))))).toEqual({ name, action: 'save', mime: 'image/webp' });
    expect(packet.slice(packet.indexOf(10) + 1)).toEqual(original);
    answer(status);
    await expect(result).resolves.toBe(status === 'ok');
    expect(port.onmessage).toBeNull();
  }
  expect(pictureActions()).toEqual({});
});
