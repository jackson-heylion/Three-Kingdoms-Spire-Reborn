/* A beat is a view of an already resolved action. Only the sequencer updates
 * stats or advances the game. Removing this layer must always be safe. */
(() => {
  'use strict';
  let current;
  const find=id=>id?document.querySelector('#game [data-testid="'+CSS.escape(id)+'"]'):null;
  function add(parent,cls,text,tag='div'){
    const el=document.createElement(tag);
    el.className=cls;
    if(text!=null)el.textContent=text;
    parent.appendChild(el);
    return el;
  }
  function position(node,x,y){
    node.style.left=x+'px';
    node.style.top=y+'px';
  }
  function center(el){
    const r=el?.getBoundingClientRect();
    if(r?.width&&r.height)return {x:r.left+r.width/2,y:r.top+r.height*.60,h:r.height,w:r.width};
  }

  // A compact call above the combatants replaces the objective only while
  // controls are locked. It stays outside #game (inert while resolving).
  function announce(layer,b,{index,total,skip}){
    const strip=add(layer,'fx-call');
    const side=b.side==='enemy'?'敌方':b.side==='player'?'我方':'战场';
    const badge=add(strip,'fx-flag',side);
    if(total>1)add(badge,'',index+'/'+total,'small');
    const copy=add(strip,'fx-copy');
    const line=add(copy,'fx-line');
    const whom=b.target&&b.from!==b.to&&b.actor?b.actor+' → '+b.target:b.actor||b.target;
    if(whom)add(line,'fx-actor',whom,'b');
    if(b.title)add(line,'fx-title',b.title,'strong');
    if(b.hit&&b.hits>1)add(line,'fx-hit',b.hit+'/'+b.hits+'击','span');
    if(b.detail)add(copy,'fx-detail',b.detail,'span');
    if(skip){
      const btn=add(strip,'fx-skip','跳过','button');
      btn.type='button';
      btn.dataset.testid='skip-combat';
      btn.setAttribute('aria-label','跳过战斗动画，直接显示结果');
      btn.addEventListener('click',e=>{e.stopPropagation();skip();});
    }
    const bar=document.querySelector('.battle-line');
    const align=()=>{
      const box=bar?.getBoundingClientRect()||{left:0,width:innerWidth,top:0,height:48};
      const arena=document.querySelector('.arena')?.clientWidth||box.width;
      const w=Math.min(innerWidth-8,Math.max(box.width,Math.min(560,arena)));
      const x=Math.max(4,Math.min(innerWidth-4-w,box.left+(box.width-w)/2));
      position(strip,x,Math.max(25,box.top+box.height/2));
      strip.style.width=w+'px';
      strip.style.minHeight=box.height+'px';
    };
    align();
    return align;
  }

  // All SVG fragments are local, static marks. Names, messages and titles
  // always go through textContent, including data restored from a save.
  const marks={
    attack:`<path d="M7 87Q44 48 95 11L59 47 90 30 57 56 83 91 51 61 21 89 41 59Z" fill="#fff7d6"/>
      <path d="M11 9L52 42 61 16 57 46 99 52 58 56 49 90 45 59 10 68 40 52Z" fill="currentColor"/>
      <path d="M11 82L71 29 45 56ZM22 27L78 76 59 55Z" fill="white"/>
      <path d="M24 16A40 40 0 0 1 88 46M71 85A40 40 0 0 1 10 54" fill="none" stroke="currentColor" stroke-width="1.7"/>`,
    guard:`<path d="M50 5L84 18V45Q84 75 50 93Q16 75 16 45V18Z" fill="#0d505bcc" stroke="currentColor" stroke-width="3"/>
      <path d="M50 13L77 24V45Q77 69 50 85Q23 69 23 45V24Z" fill="none" stroke="#ebffff" stroke-width="1.3"/>
      <path d="M50 20L55 40 72 44 55 49 50 77 45 49 28 44 45 40Z" fill="#e4ffff"/>`,
    heal:`<path d="M50 87Q10 82 9 47Q40 48 50 80Q60 48 91 47Q90 82 50 87ZM50 73Q21 42 50 9Q79 42 50 73Z" stroke="currentColor" stroke-width="3" fill="#165948cd"/>
      <path d="M50 22L54 39 63 42 54 45 50 60 46 45 37 42 46 39Z" fill="#ffffe2"/>`,
    skill:`<path d="M50 5L91 50 50 95 9 50Z" fill="#17243396" stroke="currentColor" stroke-width="2"/>
      <path d="M50 15L57 43 80 50 57 57 50 85 43 57 20 50 43 43Z" fill="currentColor"/>
      <path d="M32 20A35 35 0 0 1 80 68M68 80A35 35 0 0 1 20 32" stroke="currentColor" stroke-width="2" fill="none"/>`
  };
  const sweep=`<svg viewBox="0 0 400 90" preserveAspectRatio="none" aria-hidden="true">
    <path fill="currentColor" d="M0 49Q205 -17 395 44Q227 14 27 62L124 35Z"/>
    <path fill="#fff6c9" d="M0 56Q207 -3 362 39L345 31 400 45 344 49 369 43Q187 13 0 56Z"/>
    <path fill="currentColor" d="M52 29Q181 -6 283 16Q177 2 52 29M94 64Q190 32 300 46L196 48Z"/>
  </svg>`;
  function arc(world,src,dst){
    const trail=add(world,'fx-trail');
    position(trail,src.x,src.y);
    const dx=dst.x-src.x,dy=dst.y-src.y;
    trail.style.width=Math.hypot(dx,dy)+'px';
    trail.style.height=Math.min(src.h*.68,Math.abs(dx)*.37,119)+'px';
    trail.style.transform='translateY(-50%) rotate('+Math.atan2(dy,dx)+'rad) scaleY('+Math.sign(dx)+')';
    trail.innerHTML=sweep;
  }
  function playCard(world,b,src,dst,card){
    const art=card?.querySelector('.card-picture');
    const at=center(art||card)||src;
    if(!at||!dst)return;
    const ghost=add(world,'fx-card'+(art?'':' fx-order'));
    const x=Math.max(27,Math.min(innerWidth-27,at.x));
    const y=at.y+(at===src?at.h*.16:0);
    position(ghost,x,y);
    if(art)ghost.append(art.cloneNode(false));
    else{
      const icon=b.kind==='attack'?'swords':b.kind==='guard'?'shield':b.kind==='heal'?'heart':'flag';
      ghost.innerHTML=Ink.ic(icon);
    }
    add(ghost,'',card?.querySelector('.card-title')?.textContent||b.title||'','b');
    ghost.style.setProperty('--dx',(dst.x-x)+'px');
    ghost.style.setProperty('--dy',(dst.y-y)+'px');
  }
  function outcome(world,b,dst){
    const hp=b.hp,block=b.block;
    const blocked=b.kind==='attack'&&block<0,covered=b.protected>0;
    let kind='skill';
    if(hp<0||b.kind==='attack'||b.kind==='recoil')kind='attack';
    if(hp>0||b.kind==='heal')kind='heal';
    if(block>0||blocked||covered||b.kind==='guard')kind='guard';
    const impact=add(world,'fx-impact fx-'+kind);
    position(impact,dst.x,dst.y);
    impact.style.width=Math.min(165,dst.h*.87,dst.w*1.2)+'px';
    const crack=blocked&&hp<0?'<path d="M85 7L53 40 67 38 21 89 45 51 34 56Z" fill="#ff693e" stroke="#fff3bd" stroke-width="1.5"/>':'';
    impact.innerHTML='<svg viewBox="0 0 100 100">'+marks[kind]+crack+'</svg>';
    const score=add(world,'fx-score'+(dst.h<130&&dst.w>98&&!covered?' fx-row':''));
    position(score,Math.max(49,Math.min(innerWidth-49,dst.x)),dst.y+dst.h*.36);
    function stat(cls,name,num){
      const row=add(score,'fx-stat fx-'+cls,name,'span');
      if(num)add(row,'',num,'strong');
    }
    if(blocked&&covered)stat('guard','甲挡 '+(-block)+' · 援挡 '+b.protected);
    else if(covered)stat('guard','援军挡',b.protected);
    else if(blocked)stat('guard','抵挡',-block);
    else if(block)stat('guard','护甲',block>0?'+'+block:'−'+Math.abs(block));
    if(hp<0)stat('attack','体力','−'+Math.abs(hp));
    else if(hp>0)stat('heal','体力','+'+hp);
    else if(hp===0&&b.kind==='attack')stat('guard','无伤');
    if(!score.childElementCount)score.remove();
  }
  function clear(){
    if(!current)return;
    const {layer,source,target,align,arena,vars}=current;
    if(arena&&vars)for(const v of vars)arena.style.removeProperty(v);
    layer.remove();
    source?.classList.remove('fx-source');
    target?.classList.remove('fx-target');
    document.body.classList.remove('fx-running');
    window.removeEventListener('scroll',align);
    window.removeEventListener('resize',align);
    current=null;
  }
  function show(b,opts){
    clear();
    // Poison and battlefield hazards have a victim, not a casting hero.
    const source=b.side==='field'?null:find(b.from),target=find(b.to),card=find(b.card);
    const layer=add(document.body,'combat-fx');
    layer.dataset.testid='combat-fx';
    layer.dataset.side=b.side;
    layer.dataset.kind=b.kind;
    current={layer,source,target};
    const reposition=announce(layer,b,opts);
    document.body.classList.add('fx-running');
    if(document.body.classList.contains('motion')||matchMedia('(prefers-reduced-motion: reduce)').matches)return;

    const world=add(layer,'fx-world');
    world.setAttribute('aria-hidden','true');
    const y=scrollY,width=innerWidth;
    current.align=()=>{
      reposition();
      // If the board reflows, keep the call but never point at a stale target.
      world.hidden=innerWidth!==width;
      world.style.transform='translateY('+(y-scrollY)+'px)';
    };
    window.addEventListener('scroll',current.align,{passive:true});
    window.addEventListener('resize',current.align);
    const {duration,impact}=opts;
    const src=center(source?.querySelector('.war-art')),dst=center(target?.querySelector('.war-art'));
    const directed=src&&dst&&src.x!==dst.x;
    const dir=directed?Math.sign(dst.x-src.x):0;
    const distance=directed?Math.min(44,Math.abs(dst.x-src.x)*.1):0;
    const timing={
      '--fx-wind':impact+'ms','--fx-settle':(duration-impact)+'ms','--fx-ready':impact*.34+'ms',
      '--fx-step':dir*distance+'px','--fx-kick':dir*(b.hp<0?10:4)+'px'
    };
    current.arena=document.querySelector('.arena');
    current.vars=Object.keys(timing);
    for(const [name,value] of Object.entries(timing)){
      layer.style.setProperty(name,value);
      current.arena?.style.setProperty(name,value);
    }
    if(src)source.classList.add('fx-source');
    if(dst)target.classList.add('fx-target');
    if(dst&&(card||b.side==='enemy'&&src&&b.title))playCard(world,b,src,dst,card);
    if(directed)arc(world,src,dst);
    if(dst)outcome(world,b,dst);
  }
  globalThis.SanGuoCombatFX=Object.freeze({show,clear});
})();
