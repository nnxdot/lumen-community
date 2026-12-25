type Port = { onmessage: ((e:MessageEvent)=>void) | null; postMessage(token:string):void };
export function receiveFiles(token:string, port=(window as Window & { LumenIncoming?: Port }).LumenIncoming) {
  return new Promise<File[]>((resolve,reject)=>{
    if (!port || port.onmessage) return reject(new Error('Share unavailable'));
    const files:File[]=[];
    let size=0;
    const timer=setTimeout(()=>finish(false), 30000);
    function finish(ok:boolean) {
      clearTimeout(timer);
      if(port) port.onmessage=null;
      if(ok && files.length) resolve(files);
      else reject(new Error('Could not read the shared files'));
    }
    port.onmessage=({data})=>{
      if(typeof data==='string') return finish(data==='done');
      try {
        if(!(data instanceof ArrayBuffer) || files.length>=10) return finish(false);
        const bytes=new Uint8Array(data);
        const start=bytes.indexOf(10);
        if(start<1 || start>4096 || (size+=bytes.length-start-1)>20*1024*1024) return finish(false);
        const {name,type}=JSON.parse(new TextDecoder().decode(bytes.subarray(0,start)));
        if(typeof name!=='string'||!name||/[\\/\x00-\x1f]/.test(name)||! /^(application\/pdf|image\/(png|jpeg|webp|gif|heic|avif|heif))$/.test(type)) return finish(false);
        files.push(new File([data.slice(start+1)],name,{type}));
      } catch {finish(false)}
    };
    try {port.postMessage(token)} catch {finish(false)}
  });
}
