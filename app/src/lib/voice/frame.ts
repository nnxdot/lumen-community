import type { App } from '../state/app.svelte';
import { b64 } from '../state/work.svelte';

// Hold the stream on this device. Only one bounded frame travels with each turn.
export async function frame(video: HTMLVideoElement): Promise<Blob> {
  const w = video.videoWidth, h = video.videoHeight;
  if (!w || !h || video.readyState < 2) throw new Error('Screen is not ready. Try again.');
  const scale = Math.min(1, 1440/Math.max(w,h));
  const canvas = document.createElement('canvas');
  canvas.width = Math.round(w*scale);
  canvas.height = Math.round(h*scale);
  const ctx = canvas.getContext('2d');
  if (!ctx) throw new Error('Screen capture unavailable.');
  ctx.drawImage(video,0,0,canvas.width,canvas.height);
  return new Promise((resolve,reject)=>canvas.toBlob(blob=>blob ? resolve(blob) : reject(new Error('Capture failed.')),'image/jpeg',.86));
}

export async function uploadFrame(app: App, blob: Blob, active: ()=>boolean) {
  if (!active()) return;
  const {id} = await app.engine.call('attachment.begin',{name:'Call screen.jpg',mime:blob.type,size:blob.size});
  const piece = 192*1024;
  for (let at=0;at<blob.size;at+=piece) {
    const data = b64(new Uint8Array(await blob.slice(at,at+piece).arrayBuffer()));
    if (!active()) return;
    await app.engine.call('attachment.chunk',{id,seq:at/piece,data});
  }
  if (active()) return (await app.engine.call('attachment.end',{id})).attachment.id;
}
