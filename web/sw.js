// Bind each offline generation to the assets. Never replace a running game's
// rules mid-turn: wait for earlier tabs to close before taking control.
const prefix='tks:'+self.registration.scope+':';
const generation=prefix+'__HASH__';
const assets=__FILES__.map(file=>new URL(file,self.registration.scope).href);
self.addEventListener('install',event=>{
  event.waitUntil(caches.open(generation).then(cache=>cache.addAll(
    assets.map(url=>new Request(url,{cache:'reload'}))
  )));
});
self.addEventListener('activate',event=>{
  event.waitUntil((async()=>{
    const obsolete=(await caches.keys()).filter(k=>k.startsWith(prefix)&&k!==generation);
    await Promise.all(obsolete.map(key=>caches.delete(key)));
    await self.clients.claim();
  })());
});
self.addEventListener('fetch',event=>{
  if(event.request.method!=='GET')return;
  const url=new URL(event.request.url);
  if(event.request.mode==='navigate'){
    if(url.origin+url.pathname===self.registration.scope)url.pathname+='index.html';
    url.search='';
  }
  if(assets.includes(url.href))event.respondWith((async()=>{
    const hit=await (await caches.open(generation)).match(url.href);
    return hit||fetch(event.request);
  })());
});
