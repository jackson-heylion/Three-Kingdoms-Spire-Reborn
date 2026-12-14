/* Single Rust boundary. Exact save text, IDs and seeds are strings. Never
 * parse and stringify a saved Game in JS: its 64-bit RNG would be changed. */
(() => {
  'use strict';
  const encode=new TextEncoder(),decode=new TextDecoder('utf-8',{fatal:true});
  async function loadBytes(){
    const embedded=document.querySelector('#engine-bytes');
    if(embedded){
      const text=atob(embedded.textContent.trim());
      const bytes=new Uint8Array(text.length);
      for(let i=0;i<text.length;i++)bytes[i]=text.charCodeAt(i);
      embedded.remove();return bytes;
    }
    const response=await fetch('./tks_web.wasm');
    if(!response.ok)throw new Error('未找到战役引擎，请下载完整的离线版或重新构建。');
    return response.arrayBuffer();
  }
  async function instantiate(bytes){
    const {instance}=await WebAssembly.instantiate(bytes||await loadBytes(),{});
    const {reserve,execute,size,memory}=instance.exports;
    function call(request){
      const input=encode.encode(JSON.stringify(request)),ptr=reserve(input.length);
      if(!ptr)throw new Error('请求过大，请选择小于 32 MB 的游戏存档。');
      new Uint8Array(memory.buffer,ptr,input.length).set(input);
      const output=execute();
      const result=JSON.parse(decode.decode(new Uint8Array(memory.buffer,output,size())));
      if(Object.hasOwn(result,'Err'))throw new Error(result.Err);
      return result.Ok;
    }
    return Object.freeze({call});
  }
  globalThis.SanGuoCore=Object.freeze({instantiate,loadBytes});
})();
