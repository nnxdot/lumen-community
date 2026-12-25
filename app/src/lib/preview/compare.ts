export interface Mark {x:number; y:number; approved:boolean; note:string}

export function changed(a:Uint8ClampedArray,b:Uint8ClampedArray) {
  if(a.length!==b.length || !a.length || a.length%4) throw new Error('Mismatched frames');
  let pixels=0;
  for(let i=0;i<a.length;i+=4) {
    if(Math.max(Math.abs(a[i]-b[i]),Math.abs(a[i+1]-b[i+1]),Math.abs(a[i+2]-b[i+2]),Math.abs(a[i+3]-b[i+3]))>20) pixels++;
  }
  return 400*pixels/a.length;
}

export async function difference(a:Blob,b:Blob) {
  const first=await createImageBitmap(a);
  try {
    const last=await createImageBitmap(b);
    try {
      if (first.width!==last.width || first.height!==last.height) throw new Error('Preview dimensions changed. Reset the baseline.');
      const c=document.createElement('canvas');
      const scale=Math.min(1,1536/Math.max(first.width,first.height));
      c.width=Math.round(first.width*scale);
      c.height=Math.round(first.height*scale);
      const ctx=c.getContext('2d',{willReadFrequently:true})!;
      function sample(img:ImageBitmap) {
        ctx.clearRect(0,0,c.width,c.height);
        ctx.drawImage(img,0,0,c.width,c.height);
        return ctx.getImageData(0,0,c.width,c.height).data;
      }
      return changed(sample(first),sample(last));
    } finally {last.close()}
  } finally {first.close()}
}

export function feedback(marks:Mark[]) {
  return marks.map((m,i)=> (i+1)+'. '+(m.approved?'Approved':'Please change')+' at '+m.x+'% from left, '+m.y+'% from top. '+m.note.trim()).join('\n');
}
