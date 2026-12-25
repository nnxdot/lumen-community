// Android's main frame only. A single binary post avoids base64 copies and keeps large PNGs out of JS strings.
type Pictures = {
  postMessage(data: ArrayBuffer): void;
  onmessage: ((event: MessageEvent<string>) => void) | null;
};

export function pictureActions(port?: Pictures) {
  if (!port) return {};
  let busy = false;
  const send = (action: 'copy' | 'save', name: string, data: Uint8Array, mime: string) => {
    return new Promise<boolean>((resolve, reject) => {
      if (busy) return reject(new Error('Picture request in progress'));
      const header = new TextEncoder().encode(JSON.stringify({ action, name, mime }) + '\n');
      const packet = new Uint8Array(header.length + data.length);
      packet.set(header);
      packet.set(data, header.length);
      busy = true;
      const finish = (status: string) => {
        busy = false;
        port.onmessage = null;
        if (status === 'ok' || status === 'cancel') resolve(status === 'ok');
        else reject(new Error('Picture action failed'));
      };
      port.onmessage = (event) => finish(event.data);
      try { port.postMessage(packet.buffer); } catch { finish('error'); }
    });
  };
  return {
    copyPng: async (data: Uint8Array) => {
      if (!(await send('copy', 'picture.png', data, 'image/png'))) throw new Error('Copy cancelled');
    },
    saveBytes: (name: string, data: Uint8Array, mime: string) => send('save', name, data, mime),
  };
}

export const androidPictures = () => pictureActions((window as Window & { LumenPictures?: Pictures }).LumenPictures);
