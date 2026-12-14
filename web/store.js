/* Browser ledger: Rust checkpoints + typed action tails. Atomic rotation,
 * manual slots and stale-tab protection. No saved RNG is converted to JS. */
(() => {
  'use strict';
  const name='sanguo-dengta-v1',key=name+':local';
  const stale='另一窗口已写入新进度。为避免覆盖，请导出本局，或读取最新自动档。';
  const empty=()=>({token:'',auto:null,previous:null,slots:[null,null,null]});
  const nonce=()=>Array.from(crypto.getRandomValues(new Uint32Array(4)),n=>n.toString(16).padStart(8,'0')).join('');
  function openDB(){
    return new Promise((resolve,reject)=>{
      const req=indexedDB.open(name,1);
      req.onupgradeneeded=()=>req.result.createObjectStore('campaigns');
      req.onerror=()=>reject(req.error);
      req.onblocked=()=>reject(new Error('请关闭其他战役窗口后重试'));
      req.onsuccess=()=>resolve(req.result);
    });
  }
  function transaction(db,update){
    return new Promise((resolve,reject)=>{
      const tx=db.transaction('campaigns',update?'readwrite':'readonly');
      const rows=tx.objectStore('campaigns'),read=rows.get('ledger');
      let value,failure;
      read.onsuccess=()=>{
        try{
          value=read.result||empty();
          if(update){value=update(value);rows.put(value,'ledger');}
        }catch(e){failure=e;tx.abort();}
      };
      tx.oncomplete=()=>resolve(value);
      tx.onabort=()=>reject(failure||tx.error||new Error('本机存储写入失败'));
    });
  }
  function local(update){
    const raw=localStorage.getItem(key);let value=raw?JSON.parse(raw):empty();
    if(update){value=update(value);localStorage.setItem(key,JSON.stringify(value));}
    return value;
  }

  // Accidental corruption check, not authentication or anti-cheat.
  function digest(item){
    const s=JSON.stringify([item.format,item.snapshot,item.actions,item.chronicle,item.expected]);
    let h=2166136261;
    for(let i=0;i<s.length;i++)h=Math.imul(h^s.charCodeAt(i),16777619);
    return h>>>0;
  }
  function valid(item){
    return item?.format===1&&Array.isArray(item.actions)&&item.actions.length<=512&&
      typeof item.snapshot==='string'&&typeof item.chronicle==='string'&&digest(item)===item.hash;
  }
  function pack(view,snapshot,actions){
    const {name,stage,hero,floor,revision,max_floor,seed,hp,run_id}=view.game;
    const entry={format:1,snapshot,actions,chronicle:view.chronicle,expected:revision,
      label:{name,stage,hero,floor,hp,max_floor,seed,run_id,at:Date.now()}};
    entry.hash=digest(entry);return entry;
  }
  // Compress once on import or long-run checkpoint. A full late battle can
  // otherwise cost many megabytes of IDB serialization on every tap.
  const gzip='tks-gzip-v1:';
  async function anchor(snapshot){
    if(snapshot.length<65536||!globalThis.CompressionStream||!globalThis.DecompressionStream)return snapshot;
    try{
      const compressed=new Blob([snapshot]).stream().pipeThrough(new CompressionStream('gzip'));
      const bytes=new Uint8Array(await new Response(compressed).arrayBuffer());
      let binary='';
      for(let i=0;i<bytes.length;i+=8192)binary+=String.fromCharCode(...bytes.subarray(i,i+8192));
      const packed=gzip+btoa(binary);
      return packed.length<snapshot.length?packed:snapshot;
    }catch{return snapshot;}
  }
  async function inflate(snapshot){
    if(!snapshot.startsWith(gzip))return snapshot;
    if(!globalThis.DecompressionStream)throw new Error('该进度使用压缩存储，请在支持 gzip 的浏览器打开。');
    const bytes=Uint8Array.from(atob(snapshot.slice(gzip.length)),x=>x.charCodeAt(0));
    const reader=new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip')).getReader();
    const decoder=new TextDecoder('utf-8',{fatal:true});
    let size=0,text='';
    while(true){
      const {value,done}=await reader.read();
      if(done)return text+decoder.decode();
      size+=value.length;
      if(size>64*1024*1024){await reader.cancel();throw new Error('检查点解压后过大');}
      text+=decoder.decode(value,{stream:true});
    }
  }
  async function unpack(vm,item,keepChronicle=false){
    if(!valid(item))throw new Error('这份存档校验不通过，请尝试备份。');
    return vm.call({op:'restore',snapshot:await inflate(item.snapshot),actions:item.actions,
      expected:item.expected,chronicle:keepChronicle?undefined:item.chronicle});
  }
  async function open(){
    let db=null,ledger=empty(),type='memory',warning='';
    try{db=await openDB();}catch{ /* file: or storage denied */ }
    try{
      if(db){ledger=await transaction(db);type='idb';}
      else{
        ledger=local();localStorage.setItem(key+':probe','1');localStorage.removeItem(key+':probe');
        type='local';
      }
      if(!Array.isArray(ledger.slots)||typeof ledger.token!=='string')throw new Error('存档索引异常');
    }catch{
      type='memory';ledger=empty();
      warning='浏览器存储不可用，本次仅在内存中游玩。退出前请导出存档。';
    }
    function replace(fn){
      const token=ledger.token;
      const update=prior=>{
        if(prior.token!==token)throw new Error(stale);
        return {...fn(prior),token:nonce()};
      };
      if(type==='idb')return transaction(db,update);
      if(type==='local')return Promise.resolve(local(update));
      return Promise.resolve(update(ledger));
    }
    return {
      get type(){return type;}, get warning(){return warning;},get ledger(){return ledger;},
      close(){db?.close();},
      async refresh(){
        if(type==='idb')ledger=await transaction(db);
        else if(type==='local')ledger=local();
        return ledger;
      },
      async write(item,slot=-1){
        ledger=await replace(prev=>{
          if(slot<0)return {...prev,auto:item,previous:valid(prev.auto)?prev.auto:prev.previous};
          const slots=prev.slots.slice();slots[slot]=item;return {...prev,slots};
        });
        return type!=='memory';
      }
    };
  }
  globalThis.SanGuoStore=Object.freeze({open,anchor,pack,unpack,nonce,valid});
})();
