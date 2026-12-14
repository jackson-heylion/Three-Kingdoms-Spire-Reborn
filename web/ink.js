/* Shared marks, locally drawn illustration caches and safe markup boundaries. */
(() => {
  'use strict';
  const cache=new Map();
  function image(key,source){
    if(!cache.has(key)){
      const xml=source().replace(/^<svg\b(?![^>]*xmlns=)/,'<svg xmlns="http://www.w3.org/2000/svg"');
      cache.set(key,URL.createObjectURL(new Blob([xml],{type:'image/svg+xml'})));
    }
    return cache.get(key);
  }
  const portrait=id=>`<img class="portrait" alt="" draggable="false" src="${image('p-'+id,()=>ScrollArt.portrait(id,'portrait'))}">`;
  const picture=c=>`<img class="card-picture" alt="" draggable="false" src="${image('c-'+c.id,()=>ScrollCards.picture(c))}">`;
  const path={
    back:'M19 12H4m7-7-7 7 7 7',next:'M5 12h15m-7-7 7 7-7 7',close:'M5 5l14 14M19 5 5 19',
    menu:'M3 6h18M3 12h18M3 18h18',help:'M3 12a9 9 0 1 0 18 0 9 9 0 0 0-18 0M9 9a3 3 0 1 1 4 3q-1 1-1 2m0 2v.1',
    sound:'M3 9h4l5-4v14l-5-4H3zM16 8q4 4 0 8M19 5q7 7 0 14',mute:'M3 9h4l5-4v14l-5-4H3zM16 9l6 6m0-6-6 6',
    settings:'M2 6h10m4 0h6M2 12h4m4 0h12M2 18h12m4 0h4M12 4h4v4h-4zM6 10h4v4H6zM14 16h4v4h-4z',
    home:'M3 11l9-8 9 8m-16-1v10h5v-7h4v7h5V10',map:'M2 6l7-3 6 3 7-3v15l-7 3-6-3-7 3zM9 3v15m6-12v15',
    bag:'M5 10q7-6 14 0l2 8q-1 4-9 3-8 1-9-3zM9 7 7 3h10l-2 4m-3 5v5m-2-3h4',
    deck:'M3 8v12h12M6 5v12h12M9 2h12v12H9zM15 5l2 3-2 3-2-3z',
    book:'M12 6Q7 3 2 5v14q5-2 10 1 5-3 10-1V5q-5-2-10 1v14M5 9h4M5 12h4m6-3h4m-4 3h4',
    trophy:'M6 3h12v5q0 7-6 7-6 0-6-7zM6 5H2q0 7 5 6m11-6h4q0 7-5 6M12 15v5m-5 1h10',
    save:'M4 3h12l4 4v14H4zM8 3v6h8V3M8 21v-7h8v7',load:'M12 2v13m-5-5 5 5 5-5M3 14v6h18v-6',
    sun:'M7 12a5 5 0 1 0 10 0 5 5 0 0 0-10 0M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1 1m12 12 1 1m0-14-1 1M6 18l-1 1',
    roll:'M4 4h16v16H4zM8 8h.3m7.4 8h.3M12 12h.3M8 16h.3M16 8h.3',
    flag:'M5 22V2m0 2h14l-4 4 4 4H5M2 22h6',swords:'M3 3l5 1 13 17M3 3l1 5 11 9m-2 2 6-6M21 3l-5 1-3 4m8-5-1 5-4 3M9 14l-6 7m2-8 6 6',
    shield:'M12 2l9 4v6q-2 7-9 10-7-3-9-10V6zM12 6v11m-5-7h10',
    heart:'M12 21 3 12Q-1 2 8 4l4 3 4-3q9-2 5 8z',gold:'M2 12a10 10 0 1 0 20 0 10 10 0 0 0-20 0M9 9h6v6H9z',
    bottle:'M8 2h8M9 2v6q-10 8-2 13h10q8-5-2-13V2M6 13h12',
    clock:'M3 12a9 9 0 1 0 18 0 9 9 0 0 0-18 0M12 6v6l4 3',check:'M4 12l5 5L20 6',
    pin:'M12 2a8 8 0 0 0-8 8q0 5 8 12 8-7 8-12a8 8 0 0 0-8-8M9 10a3 3 0 1 0 6 0 3 3 0 0 0-6 0',
    eye:'M2 12q10-15 20 0-10 15-20 0M9 12a3 3 0 1 0 6 0 3 3 0 0 0-6 0',
    flame:'M12 2q0 6-6 9l-1-3C-2 24 24 27 20 11l-2 3q-1-9-6-12z',
    star:'M12 2l3 7 7 3-7 3-3 7-3-7-7-3 7-3z',history:'M3 12a9 9 0 1 1 3 7M3 6v6h6m3-5v5l4 3'
  };
  const ic=name=>`<svg class="ic" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${path[name]||path.star}"/></svg>`;
  const entities={'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'};
  const esc=s=>String(s??'').replace(/[&<>"']/g,ch=>entities[ch]);
  function btn(id,label,cls='',config={}){
    const {disabled=false,selected,tip,icon}=config;
    const aria=tip?` aria-label="${esc(tip)}" title="${esc(tip)}"`:'';
    return `<button type="button" data-testid="${esc(id)}" class="${esc(cls)}${selected?' selected':''}"${aria}${disabled?' disabled':''}${selected===undefined?'':` aria-pressed="${!!selected}"`}>${icon?ic(icon):''}${label}</button>`;
  }
  const tool=(id,icon,tip)=>btn(id,'','tool',{tip,icon});
  const face=id=>`<span class="face ${['sun','zhuge','guanyu','lubu','cao'].includes(id)?'friendly':''}">${portrait(id)}</span>`;
  const bar=(value,max,cls='')=>`<span class="bar ${cls}"><i style="width:${Math.max(0,Math.min(100,value*100/Math.max(1,max))) }%"></i></span>`;
  const pair=(name,value)=>`<div class="pair"><span>${esc(name)}</span><strong>${esc(value)}</strong></div>`;
  const empty=msg=>`<p class="subtle">${esc(msg)}</p>`;
  const stage={start:'卷首',map:'行军',story:'奇遇',combat:'交战',market:'军市',camp:'扎营',reward:'战利品',ancient:'赐福',won:'大捷',lost:'败退'};
  const kind={strike:'武技',sweep:'横扫',guard:'守御',power:'军略',heal:'援护',scheme:'谋略',hex:'制敌',curse:'负担'};
  const heroes={
    guanyu:['云长','义薄云天','积攒气势，挥刀破阵。攻守均衡，适合初次出征。','#79c7a8'],
    zhuge:['孔明','羽扇纶巾','运筹帷幄，检索关键牌，将每一道军令用在刀刃。','#b2dcdb'],
    sun:['弓腰姬','弦惊千骑','弃换手牌，衔接连段，以快打快。','#ef9678'],
    cao:['孟德','挟令驱虎','统兵调度，集结援军，走一步看三步。','#90b6db'],
    lubu:['奉先','天下无双','以伤换势，积怒爆发。留好退路，再图一击。','#e2ab63']
  };
  globalThis.Ink=Object.freeze({esc,ic,btn,tool,face,portrait,picture,bar,pair,empty,stage,kind,heroes});
})();
